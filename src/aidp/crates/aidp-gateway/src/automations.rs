//! Automations: cron, interval, webhook and event triggers that start sessions.
//! Guards: 5-hour rate-limit window utilization and anti-loop on own events.

use crate::automation_command::{run_command, CommandExit, CommandInvocation};
use crate::lenient_body::lenient_body;
use crate::models::automation_dry_run::AutomationDryRun;
use crate::models::automation_error_event::AutomationErrorEvent;
use crate::models::automation_run_event::AutomationRunEvent;
use crate::models::automation_saved_event::AutomationSavedEvent;
use crate::models::automation_skipped_event::AutomationSkippedEvent;
use crate::models::automation_upsert::AutomationUpsert;
use crate::models::constants::automation_command::{
    exit_code_error, timeout_error, DEFAULT_TIMEOUT_SECONDS, PROGRAM_REQUIRED,
};
use crate::models::constants::automation_runs::{
    MAX_CONCURRENT_RUNS, MAX_EVENT_CHAIN_DEPTH, SKIPPED_ALREADY_RUNNING, SKIPPED_TOO_MANY_RUNS,
};
use crate::models::delivery_decision::DeliveryDecision;
use crate::models::enums::automation_run_status::AutomationRunStatus;
use crate::models::enums::delivery_kind::DeliveryKind;
use crate::models::enums::trace_data::TraceData;
use crate::models::enums::trace_outcome::TraceOutcome;
use crate::models::enums::trace_step_kind::TraceStepKind;
use crate::models::enums::HttpMethod;
use crate::models::launch_options::LaunchOptions;
use crate::models::outgoing_delivery::OutgoingDelivery;
use crate::template::{render, render_map};
use aidp_agents::models::constants::mcp::{HTTPS_SCHEME, HTTP_SCHEME};
use aidp_core::clock::{Clock, SystemClock};
use aidp_core::models::enums::run_status::RunStatus;
use aidp_gateway_base::bus::Bus;
use aidp_gateway_base::ids::new_id;
use aidp_gateway_base::models::api_refusal::ApiRefusal;
use aidp_gateway_base::models::constants::bus_events::{
    SESSION_DEQUEUED_EVENT, SESSION_QUESTION_EVENT,
};
use aidp_gateway_base::models::constants::engine::ENGINE_PROMPT;
use aidp_gateway_base::models::enums::dequeue_reason::DequeueReason;
use aidp_gateway_base::models::enums::launched_run::LaunchedRun;
use aidp_gateway_base::models::enums::store_error::StoreError;
use aidp_gateway_base::models::enums::{api_status::ApiStatus, session_status::SessionStatus};
use aidp_gateway_base::models::{
    launch::Launch, origin::Origin, session_record::SessionRecord, start_request::StartRequest,
};
use aidp_gateway_base::store::{
    append_jsonl, document_error_of, read_json_checked, read_jsonl, save_document,
    UnreadableDocument, MAX_SCAN_BYTES,
};
use aidp_gateway_base::time::now_iso;
use aidp_gateway_runs::launcher::RunLauncher;
use aidp_gateway_runs::native_runs::dispatch::autonomous_env;
use aidp_gateway_runs::native_runs::EVENT_RUN_ENDED;
use aidp_gateway_sessions::models::object_view::ObjectView;
use aidp_gateway_sessions::models::question_text::QuestionText;
use aidp_gateway_sessions::projects::Projects;
use aidp_gateway_sessions::sessions::{
    SessionManager, EVENT_SESSION_ENDED, SESSION_RELAUNCHING_KEY,
};
use aidp_util::carried_error::CarriedError;
use aidp_util::http::{APPLICATION_JSON, CONTENT_TYPE};
use aidp_util::sync::lock;
use aidp_util::text::head;
use anyhow::{anyhow, bail};
use chrono::{DateTime, Duration, Local, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration as StdDuration;
use tracing::{error, info, warn};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Trigger {
    Cron {
        expr: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        timezone: Option<String>,
    },
    Every {
        minutes: f64,
    },
    At {
        iso: String,
    },
    Webhook,
    Event {
        on: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        filter: Option<BTreeMap<String, String>>,
    },
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Action {
    Launch {
        project_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        engine: Option<String>,
        template_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        target: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        inputs: Option<BTreeMap<String, String>>,
        #[serde(flatten)]
        options: LaunchOptions,
        /// Gateway session id whose vault-run artefacts feed the launched session's prompt.
        /// Rendered like the other fields; not offered on `Action::Prompt`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        context_from: Option<String>,
        /// Auto-approve every gate of the native run this launch starts.
        #[serde(default)]
        autonomous: bool,
    },
    Prompt {
        project_id: String,
        prompt: String,
        #[serde(flatten)]
        options: LaunchOptions,
    },
    /// No shell, no templating (payloads are untrusted): the child gets `AIDP_AUTOMATION_ID`,
    /// `AIDP_AUTOMATION_RUN_ID` and `AIDP_AUTOMATION_CONTEXT` as environment variables.
    Command {
        program: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        cwd: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        timeout_seconds: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        env: Option<BTreeMap<String, String>>,
    },
    Webhook {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        method: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        body: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[cfg_attr(feature = "ts", ts(optional))]
        headers: Option<BTreeMap<String, String>>,
    },
    #[serde(rename = "none")]
    NoOp,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Delivery {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub url: Option<String>,
    /// Fire on these outcomes only (default all): done, failed, cancelled, skipped, question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub on: Option<Vec<String>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Automation {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub description: Option<String>,
    pub enabled: bool,
    pub trigger: Trigger,
    pub action: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub delivery: Option<Delivery>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_run_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub last_status: Option<String>,
    /// Computed, never persisted.
    #[serde(default)]
    pub next_run_at: Option<String>,
    #[serde(default)]
    pub run_count: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AutomationRun {
    pub id: String,
    pub automation_id: String,
    pub automation_name: String,
    pub reason: String,
    pub started_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<String>,
    /// started | done | failed | cancelled | skipped
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub queue_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Automations whose events led to this run; absent for a run no automation led to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_depth: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trace: Vec<TraceStep>,
}

/// One step of the automation trace: trigger, filter, guardrail, action, delivery.
/// The same code builds it for a real run and for the unrecorded dry-run.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TraceStep {
    /// trigger | filter | guardrail | action | delivery
    pub step: String,
    /// matched | rejected | passed | blocked | rendered | planned | skipped | pending | na
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub data: Value,
    pub at: String,
}

/// The JSON of a bus payload; `null` if it cannot be serialised, which these cannot.
fn payload_of(payload: impl Serialize) -> Value {
    serde_json::to_value(payload).unwrap_or_default()
}

/// A run of `a` that starts now.
fn new_run(a: &Automation, reason: &str) -> AutomationRun {
    AutomationRun {
        id: new_id(),
        automation_id: a.id.clone(),
        automation_name: a.name.clone(),
        reason: reason.to_string(),
        started_at: now_iso(),
        ended_at: None,
        status: AutomationRunStatus::Started.as_str().to_string(),
        session_id: None,
        queue_id: None,
        error: None,
        note: None,
        chain_depth: None,
        trace: Vec::new(),
    }
}

/// Sets the `automation` and `now` keys every template of a run can read.
fn stamp_context(rctx: &mut Value, a: &Automation, now: &str) {
    rctx["automation"] = json!({ "id": a.id, "name": a.name });
    rctx["now"] = json!(now);
}

/// The trace step of the trigger that started the run.
fn trigger_step(reason: &str) -> TraceStep {
    trace_step(
        TraceStepKind::Trigger.as_str(),
        TraceOutcome::Matched.as_str(),
        None,
        json!({ "reason": reason }),
    )
}

/// The guardrail step of an action that starts no session.
fn no_session_step() -> TraceStep {
    trace_step(
        TraceStepKind::Guardrail.as_str(),
        TraceOutcome::NotApplicable.as_str(),
        Some(DETAIL_NO_SESSION.to_string()),
        Value::Null,
    )
}

/// The context a dry run renders with: the event's for an event trigger, else the payload.
fn dry_run_context(a: &Automation, payload: Value) -> Value {
    let event = payload.get("event").cloned();
    match (&a.trigger, &event) {
        (Trigger::Event { .. }, Some(ev)) => event_context(ev),
        _ => {
            let mut rctx = json!({ "payload": payload });
            if let Some(ev) = &event {
                rctx["event"] = ev.clone();
            }
            rctx
        }
    }
}

/// The filter step of a dry run, and whether the trigger lets the run through.
fn dry_run_filter(trigger: &Trigger, event: Option<&Value>) -> (TraceStep, bool) {
    let (outcome, detail) = match trigger {
        Trigger::Event { .. } => {
            let ty = event.and_then(|e| e["type"].as_str()).unwrap_or("");
            let data = event.map(|e| e["data"].clone()).unwrap_or(Value::Null);
            match event_trigger_matches(trigger, ty, &data) {
                Ok(()) => (TraceOutcome::Passed, None),
                Err(reason) => (TraceOutcome::Rejected, Some(reason)),
            }
        }
        Trigger::Webhook => (
            TraceOutcome::NotApplicable,
            Some("webhook triggers have no filter".to_string()),
        ),
        _ => (
            TraceOutcome::NotApplicable,
            Some("no filter concept for this trigger".to_string()),
        ),
    };
    let passes = !matches!(outcome, TraceOutcome::Rejected);
    let step = trace_step(
        TraceStepKind::Filter.as_str(),
        outcome.as_str(),
        detail,
        Value::Null,
    );
    (step, passes)
}

/// Appends the delivery step: planned once the run is settled, pending while it is `started`.
fn trace_run_delivery(a: &Automation, run: &mut AutomationRun) {
    if run.status == AutomationRunStatus::Started.as_str() {
        run.trace.push(trace_step(
            TraceStepKind::Delivery.as_str(),
            TraceOutcome::Pending.as_str(),
            Some(
                "outcome not yet settled; delivery re-evaluated when the session ends".to_string(),
            ),
            Value::Null,
        ));
    } else {
        let step = delivery_trace(&a.delivery, &run.status, None);
        run.trace.push(step);
    }
}

/// The launch of an automation: `base` stamped with its origin, ids and the autonomous switch.
fn automation_start_request(
    base: StartRequest,
    reason: &str,
    automation: &Automation,
    run_id: &str,
) -> StartRequest {
    StartRequest {
        origin: Some(Origin {
            kind: reason.to_string(),
            r#ref: Some(automation.id.clone()),
            label: Some(automation.name.clone()),
        }),
        automation_id: Some(automation.id.clone()),
        automation_run_id: Some(run_id.to_string()),
        env: autonomous_env(),
        ..base
    }
}

fn trace_step(step: &str, outcome: &str, detail: Option<String>, data: Value) -> TraceStep {
    TraceStep {
        step: step.to_string(),
        outcome: outcome.to_string(),
        detail,
        data,
        at: now_iso(),
    }
}

fn trace_value(data: TraceData) -> Value {
    serde_json::to_value(data).unwrap_or_default()
}

/// The action/rendered step shared by the real run and the dry-run.
/// It logs header names only, never a header value, since values can carry a secret.
fn render_action_trace(action: &Action, rctx: &Value) -> TraceStep {
    match action {
        Action::Launch {
            project_id,
            template_id,
            target,
            inputs,
            ..
        } => {
            let pid = render(project_id, rctx);
            let data = trace_value(TraceData::Launch {
                project_id: if pid.is_empty() {
                    project_id.clone()
                } else {
                    pid
                },
                template_id: render(template_id, rctx),
                target: target.as_ref().map(|t| render(t, rctx)),
                inputs: render_map(inputs, rctx),
            });
            trace_step(
                TraceStepKind::Action.as_str(),
                TraceOutcome::Rendered.as_str(),
                None,
                data,
            )
        }
        Action::Prompt { prompt, .. } => {
            let rendered = render(prompt, rctx);
            trace_step(
                TraceStepKind::Action.as_str(),
                TraceOutcome::Rendered.as_str(),
                None,
                trace_value(TraceData::Prompt {
                    prompt: head(&rendered, 300).to_string(),
                }),
            )
        }
        Action::Webhook {
            url,
            method,
            headers,
            ..
        } => {
            let header_names: Vec<String> = headers
                .as_ref()
                .map(|h| h.keys().cloned().collect())
                .unwrap_or_default();
            let data = trace_value(TraceData::Webhook {
                url: aidp_integrations::redact_url(&render(url, rctx)),
                method: method.clone().unwrap_or_else(|| "POST".to_string()),
                header_names,
            });
            trace_step(
                TraceStepKind::Action.as_str(),
                TraceOutcome::Rendered.as_str(),
                None,
                data,
            )
        }
        Action::Command {
            program, args, cwd, ..
        } => trace_step(
            TraceStepKind::Action.as_str(),
            TraceOutcome::Rendered.as_str(),
            None,
            trace_value(TraceData::Command {
                program: program.clone(),
                cwd: cwd.clone(),
                arg_count: args.len(),
            }),
        ),
        Action::NoOp => trace_step(
            TraceStepKind::Action.as_str(),
            TraceOutcome::Rendered.as_str(),
            None,
            Value::Null,
        ),
    }
}

/// The rules `deliver` applies and the trace reports.
fn delivery_decision<'a>(delivery: Option<&'a Delivery>, outcome: &str) -> DeliveryDecision<'a> {
    let Some(d) = delivery else {
        return DeliveryDecision::Skip("no delivery configured".to_string());
    };
    if d.kind != DeliveryKind::Webhook.as_str() {
        return DeliveryDecision::Skip(format!("delivery kind \"{}\" not applicable", d.kind));
    }
    let Some(url) = d.url.as_deref().filter(|u| !u.is_empty()) else {
        return DeliveryDecision::Skip("no delivery url configured".to_string());
    };
    match &d.on {
        Some(on) if !on.iter().any(|o| o == outcome) => {
            DeliveryDecision::Skip(format!("outcome \"{outcome}\" not in delivery.on"))
        }
        _ => DeliveryDecision::Send(url),
    }
}

/// The delivery step, planned or skipped.
/// `hypothetical_detail` set marks the delivery as not actually sent (dry-run).
fn delivery_trace(
    delivery: &Option<Delivery>,
    outcome: &str,
    hypothetical_detail: Option<&str>,
) -> TraceStep {
    match delivery_decision(delivery.as_ref(), outcome) {
        DeliveryDecision::Send(url) => trace_step(
            TraceStepKind::Delivery.as_str(),
            TraceOutcome::Planned.as_str(),
            hypothetical_detail.map(|s| s.to_string()),
            trace_value(TraceData::Delivery {
                url: aidp_integrations::redact_url(url),
                outcome: outcome.to_string(),
            }),
        ),
        DeliveryDecision::Skip(why) => trace_step(
            TraceStepKind::Delivery.as_str(),
            TraceOutcome::Skipped.as_str(),
            Some(why),
            Value::Null,
        ),
    }
}

/// Most recent runs scanned to find the one a native run belongs to.
const RUNS_SCANNED: usize = 10_000;
/// Wait before an `at` automation refused admission is tried again.
const AT_RETRY_SECONDS: i64 = 60;
/// State file holding the persisted automations.
const AUTOMATIONS_FILE: &str = "automations.json";
/// Append-only file of automation runs.
const RUNS_FILE: &str = "automation-runs.jsonl";
/// Delivery text label for a session started from a bare prompt.
const TEMPLATE_LABEL_PROMPT: &str = "prompt";
const WEBHOOK_METHOD_REFUSED: &str = "webhook method must be POST or PUT";
/// Event pattern matching every event type.
const PATTERN_ALL: &str = "*";
/// Suffix of an event pattern matching a type prefix.
const PATTERN_PREFIX_SUFFIX: &str = ".*";
/// Prefix of every automation bus event, ignored by event triggers.
const AUTOMATION_EVENT_PREFIX: &str = "automation.";
/// Prefix of the bus events mirroring GitHub webhook deliveries.
const GITHUB_EVENT_PREFIX: &str = "github.";
/// Bus event emitted when an automation fails outside a run.
const EVENT_AUTOMATION_ERROR: &str = "automation.error";
/// Run reason of an event-triggered run.
const REASON_EVENT: &str = "event";
/// Trace detail of a guardrail that does not apply to an action starting no session.
const DETAIL_NO_SESSION: &str = "not applicable: this action starts no session";
/// Delivery outcome: the session asked a question.
const OUTCOME_QUESTION: &str = "question";

/// Bus event emitted when a due automation is not launched.
const AUTOMATION_SKIPPED_EVENT: &str = "automation.skipped";
/// Trigger label of a scheduled (cron or interval) automation run.
const TRIGGER_CRON: &str = "cron";

/// Marks one automation as running; dropping it releases the automation.
/// After `keep_until_settled`, `release_pending` owns the release instead.
pub struct InFlightGuard {
    engine: Arc<AutomationEngine>,
    id: Option<String>,
}

impl InFlightGuard {
    /// Keeps the in-flight mark until `run.id` settles instead of releasing on drop.
    /// Disarms `Drop` so the mark is not removed twice.
    fn keep_until_settled(mut self, run: &AutomationRun) {
        let Some(automation_id) = self.id.take() else {
            return;
        };
        lock(&self.engine.pending_runs).insert(
            run.id.clone(),
            PendingRun {
                automation_id,
                session_id: run.session_id.clone(),
                queue_id: run.queue_id.clone(),
                restored: false,
            },
        );
        self.engine.reconcile_pending(false);
    }
}

impl Drop for InFlightGuard {
    fn drop(&mut self) {
        if let Some(id) = self.id.take() {
            lock(&self.engine.in_flight).remove(&id);
        }
    }
}

/// One of the [`MAX_CONCURRENT_RUNS`] run threads; dropping it frees the slot, a panic included.
struct RunSlot(Arc<AtomicUsize>);

impl Drop for RunSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A Launch/Prompt run whose in-flight mark outlives its guard, keyed by run id.
/// Holds no guard and no `Arc`, so it creates no reference cycle.
struct PendingRun {
    automation_id: String,
    session_id: Option<String>,
    queue_id: Option<String>,
    /// Loaded from disk and not yet seen running by a scheduler pass: closing it delivers nothing.
    restored: bool,
}

pub struct AutomationEngine {
    file: PathBuf,
    runs_file: PathBuf,
    load_error: Option<String>,
    list: Mutex<Vec<Automation>>,
    runs: Mutex<HashMap<String, AutomationRun>>,
    run_log: Mutex<Option<HashMap<String, AutomationRun>>>,
    active_runs: Arc<AtomicUsize>,
    next: Mutex<HashMap<String, DateTime<Utc>>>,
    in_flight: Mutex<HashSet<String>>,
    pending_runs: Mutex<HashMap<String, PendingRun>>,
    /// Held while a run is closed, so it closes and delivers once.
    settle_gate: Mutex<()>,
    sessions: Arc<SessionManager>,
    projects: Arc<Projects>,
    bus: Arc<Bus>,
    launcher: Mutex<Option<Arc<RunLauncher>>>,
    /// Feeds the delivery worker; `None` posts on the calling thread.
    outbox: Mutex<Option<mpsc::Sender<OutgoingDelivery>>>,
}

fn pattern_matches(pattern: &str, ty: &str) -> bool {
    pattern == PATTERN_ALL
        || pattern == ty
        || (pattern.ends_with(PATTERN_PREFIX_SUFFIX)
            && ty.starts_with(&pattern[..pattern.len() - 1]))
}

fn value_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Whether an `Event` trigger fires for `event_type`/`data`; `Err` names the failing part.
/// Shared by the real dispatch path and the dry-run; a non-`Event` trigger never matches.
pub fn event_trigger_matches(
    trigger: &Trigger,
    event_type: &str,
    data: &Value,
) -> Result<(), String> {
    let Trigger::Event { on, filter } = trigger else {
        return Err("not an event trigger".to_string());
    };
    if !on.iter().any(|p| pattern_matches(p, event_type)) {
        return Err(format!("event \"{event_type}\" matches none of {on:?}"));
    }
    if let Some(f) = filter {
        for (k, v) in f {
            let actual = value_str(&data[k.as_str()]);
            if actual != *v {
                return Err(format!(
                    "filter key \"{k}\" expected \"{v}\" got \"{actual}\""
                ));
            }
        }
    }
    Ok(())
}

/// The automation run status of an ended native run, `None` while it is still live.
fn ended_run_status(status: RunStatus) -> Option<&'static str> {
    match status {
        RunStatus::Done => Some(AutomationRunStatus::Done.as_str()),
        RunStatus::Failed => Some(AutomationRunStatus::Failed.as_str()),
        RunStatus::Cancelled => Some(AutomationRunStatus::Cancelled.as_str()),
        RunStatus::Pending | RunStatus::Running | RunStatus::WaitingGate | RunStatus::Paused => {
            None
        }
    }
}

/// The rendering context of an event run, shared with its dry-run.
fn event_context(event: &Value) -> Value {
    json!({ "event": event, "payload": event["data"] })
}

fn parse_time(iso: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

/// When `a` is due, an interval being counted from its last run and due at once when overdue.
fn first_due(a: &Automation, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    if !matches!(a.trigger, Trigger::Every { .. }) {
        return next_for(&a.trigger, now);
    }
    let since = parse_time(a.last_run_at.as_deref().unwrap_or(&a.created_at)).unwrap_or(now);
    next_for(&a.trigger, since).map(|due| due.max(now))
}

/// Whether the date of an `at` automation passed since it was saved without any run.
fn missed_at(a: &Automation, now: DateTime<Utc>) -> bool {
    let Trigger::At { iso } = &a.trigger else {
        return false;
    };
    let (Some(due), Some(saved)) = (parse_time(iso), parse_time(&a.updated_at)) else {
        return false;
    };
    let ran = a
        .last_run_at
        .as_deref()
        .and_then(parse_time)
        .is_some_and(|run| run >= due);
    a.enabled && saved < due && due <= now && !ran
}

/// When a trigger fires next, counted from `from`.
fn next_for(t: &Trigger, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
    match t {
        Trigger::Cron { expr, .. } => crate::cron::parse(expr)
            .ok()?
            .next_after(from.with_timezone(&Local))
            .map(|d| d.with_timezone(&Utc)),
        Trigger::Every { minutes } => {
            Some(from + Duration::seconds((minutes.max(1.0) * 60.0) as i64))
        }
        Trigger::At { iso } => {
            let t = DateTime::parse_from_rfc3339(iso).ok()?.with_timezone(&Utc);
            if t > from {
                Some(t)
            } else {
                None
            }
        }
        Trigger::Webhook | Trigger::Event { .. } => None,
    }
}

/// The unreadable-document report of `automations.json` under `state_dir`, when it is one.
pub fn document_error(state_dir: &Path) -> Option<UnreadableDocument> {
    document_error_of::<Vec<Automation>>(state_dir, AUTOMATIONS_FILE)
}

/// Cuts the run journal to the window [`read_jsonl`] reads, so it stops growing without bound.
fn trim_run_log(file: &Path) {
    let Ok(length) = std::fs::metadata(file).map(|metadata| metadata.len()) else {
        return;
    };
    if length <= MAX_SCAN_BYTES {
        return;
    }
    if let Err(e) = keep_from(file, length - MAX_SCAN_BYTES) {
        warn!("cannot trim {}: {e}", file.display());
    }
}

/// Rewrites `file` with the whole lines that follow the first newline at or after `offset`.
fn keep_from(file: &Path, offset: u64) -> std::io::Result<()> {
    let mut handle = std::fs::File::open(file)?;
    handle.seek(SeekFrom::Start(offset))?;
    let mut tail = Vec::new();
    handle.read_to_end(&mut tail)?;
    let Some(newline) = tail.iter().position(|byte| *byte == b'\n') else {
        return Ok(());
    };
    aidp_util::fs::write_atomic(file, &tail[newline + 1..])
}

fn post_delivery(bus: &Bus, delivery: &OutgoingDelivery) {
    let url = delivery.url.as_str();
    if let Err(e) = crate::net::agent().post(url).send_json(&delivery.body) {
        let detail = aidp_integrations::redact_url_in(&e.to_string(), url);
        bus.emit(
            EVENT_AUTOMATION_ERROR,
            payload_of(AutomationErrorEvent {
                automation_id: &delivery.automation_id,
                name: &delivery.name,
                error: format!("delivery: {detail}"),
            }),
        );
    }
}

impl AutomationEngine {
    /// Routes launches through the native-by-default launcher; without it they stay sessions.
    pub fn set_launcher(&self, launcher: Arc<RunLauncher>) {
        *lock(&self.launcher) = Some(launcher);
        self.restore_native_marks();
    }

    /// The native run `run_id`, when it is one.
    fn native_status(&self, run_id: &str) -> Option<RunStatus> {
        let launcher = lock(&self.launcher).clone()?;
        launcher.native().get(run_id).map(|view| view.status)
    }

    /// Takes back the native runs left `started` by a daemon stop: live ones are marked again,
    /// ended ones are closed, as no `run.ended` will come for them.
    fn restore_native_marks(&self) {
        for run in self.list_runs(None, RUNS_SCANNED) {
            if run.status != AutomationRunStatus::Started.as_str() {
                continue;
            }
            let Some(native_id) = run.session_id.as_deref() else {
                continue;
            };
            let Some(status) = self.native_status(native_id) else {
                continue;
            };
            if ended_run_status(status).is_some() {
                self.settle_native_run(native_id);
                continue;
            }
            lock(&self.in_flight).insert(run.automation_id.clone());
            let pending = PendingRun {
                automation_id: run.automation_id,
                session_id: run.session_id.clone(),
                queue_id: None,
                restored: false,
            };
            lock(&self.pending_runs).insert(run.id, pending);
        }
    }

    /// Closes the automation run of the native run `native_id` once it ended, and frees its
    /// automation. A native run that is still live, or not an automation's, is left alone.
    fn settle_native_run(&self, native_id: &str) {
        let Some(status) = self.native_status(native_id).and_then(ended_run_status) else {
            return;
        };
        let Some(run) = self.latest_run(|run| run.session_id.as_deref() == Some(native_id)) else {
            return;
        };
        let run_id = run.id;
        if run.status == AutomationRunStatus::Started.as_str() {
            self.settle_run(&run_id, status, None, None);
        }
        self.release_pending(|pending_run_id, _| pending_run_id == run_id);
    }

    fn launch(&self, request: StartRequest, autonomous: bool) -> anyhow::Result<LaunchedRun> {
        let launcher = lock(&self.launcher).clone();
        match launcher {
            Some(launcher) => launcher.launch(request, autonomous),
            None => Ok(LaunchedRun::Session(self.sessions.start(request)?)),
        }
    }

    /// True when the run holds a session, a queue slot or a native run whose end settles it.
    fn settles_with_session(&self, run: &AutomationRun) -> bool {
        run.queue_id.is_some()
            || run.session_id.as_deref().is_some_and(|id| {
                self.sessions.get(id).is_some() || self.native_status(id).is_some()
            })
    }

    pub fn load(
        state_dir: &Path,
        sessions: Arc<SessionManager>,
        projects: Arc<Projects>,
        bus: Arc<Bus>,
    ) -> Arc<Self> {
        let file = state_dir.join(AUTOMATIONS_FILE);
        let runs_file = state_dir.join(RUNS_FILE);
        trim_run_log(&runs_file);
        let (list, load_error) = match read_json_checked::<Vec<Automation>>(&file) {
            Ok(list) => (list.unwrap_or_default(), None),
            Err(error) => {
                error!(
                    "{} cannot be read, it is left untouched: {error}",
                    file.display()
                );
                (Vec::new(), Some(error))
            }
        };
        let engine = Arc::new(AutomationEngine {
            file,
            runs_file,
            load_error,
            list: Mutex::new(list),
            runs: Mutex::new(HashMap::new()),
            run_log: Mutex::new(None),
            active_runs: Arc::new(AtomicUsize::new(0)),
            next: Mutex::new(HashMap::new()),
            in_flight: Mutex::new(HashSet::new()),
            pending_runs: Mutex::new(HashMap::new()),
            settle_gate: Mutex::new(()),
            sessions,
            projects,
            bus,
            launcher: Mutex::new(None),
            outbox: Mutex::new(None),
        });
        let now = SystemClock.now_utc();
        for a in engine.list_raw() {
            engine.reschedule(&a);
            if missed_at(&a, now) {
                lock(&engine.next).insert(a.id.clone(), now);
            }
        }
        engine.restore_pending();
        info!(
            "{} automation(s), {} scheduled",
            lock(&engine.list).len(),
            lock(&engine.next).len()
        );
        engine
    }

    /// Claims again the automations whose run was waiting on a session when the daemon stopped.
    fn restore_pending(&self) {
        let latest: HashMap<String, AutomationRun> = read_jsonl::<AutomationRun>(&self.runs_file)
            .into_iter()
            .map(|run| (run.id.clone(), run))
            .collect();
        for run in latest.into_values() {
            if run.status != AutomationRunStatus::Started.as_str()
                || !self.settles_with_session(&run)
            {
                continue;
            }
            lock(&self.in_flight).insert(run.automation_id.clone());
            lock(&self.pending_runs).insert(
                run.id.clone(),
                PendingRun {
                    automation_id: run.automation_id.clone(),
                    session_id: run.session_id.clone(),
                    queue_id: run.queue_id.clone(),
                    restored: true,
                },
            );
            lock(&self.runs).insert(run.id.clone(), run);
        }
    }

    /// Scheduler tick + event hooks. Call once after `load`.
    pub fn start_threads(self: &Arc<Self>, shutdown: Arc<aidp_gateway_base::shutdown::Shutdown>) {
        let (outbox, deliveries) = mpsc::channel::<OutgoingDelivery>();
        *lock(&self.outbox) = Some(outbox);
        let bus = self.bus.clone();
        thread::spawn(move || {
            for delivery in deliveries {
                aidp_gateway_base::threads::guarded(
                    aidp_gateway_base::threads::AUTOMATIONS_DELIVERY,
                    || post_delivery(&bus, &delivery),
                );
            }
        });

        let me = self.clone();
        let shutdown_tick = shutdown.clone();
        thread::spawn(move || {
            let _loop_guard = aidp_gateway_base::threads::enter_loop(
                aidp_gateway_base::threads::AUTOMATIONS_SCHEDULER,
            );
            loop {
                if shutdown_tick.is_set() {
                    break;
                }
                if !shutdown_tick.sleep(StdDuration::from_secs(5)) {
                    break;
                }
                aidp_gateway_base::threads::guarded(
                    aidp_gateway_base::threads::AUTOMATIONS_SCHEDULER,
                    || me.scheduler_pass(),
                );
            }
        });

        let me = self.clone();
        let shutdown_bus = shutdown;
        let rx = self.bus.subscribe();
        thread::spawn(move || {
            let _loop_guard =
                aidp_gateway_base::threads::enter_loop(aidp_gateway_base::threads::AUTOMATIONS_BUS);
            for ev in rx.iter() {
                if shutdown_bus.is_set() {
                    break;
                }
                aidp_gateway_base::threads::guarded(
                    aidp_gateway_base::threads::AUTOMATIONS_BUS,
                    || me.on_bus_event(&ev),
                );
            }
        });
    }

    /// One scheduler pass: reschedules every due automation, then launches it.
    fn scheduler_pass(self: &Arc<Self>) {
        self.reconcile_pending(true);
        let now = SystemClock.now_utc();
        let due: Vec<String> = lock(&self.next)
            .iter()
            .filter(|(_, t)| **t <= now)
            .map(|(id, _)| id.clone())
            .collect();
        for id in due {
            let Some(a) = self.get(&id) else {
                lock(&self.next).remove(&id);
                continue;
            };
            {
                match next_for(&a.trigger, now) {
                    Some(t) => {
                        lock(&self.next).insert(id.clone(), t);
                    }
                    None => {
                        lock(&self.next).remove(&id);
                    }
                }
            }
            let at = matches!(a.trigger, Trigger::At { .. });
            if !self.launch_due(a, TRIGGER_CRON, json!({})) && at {
                let retry = now + Duration::seconds(AT_RETRY_SECONDS);
                lock(&self.next).insert(id, retry);
            }
        }
    }

    /// Claims `id` for one run; `None` when a run of that automation is still in flight.
    fn try_mark_in_flight(self: &Arc<Self>, id: &str) -> Option<InFlightGuard> {
        if !lock(&self.in_flight).insert(id.to_string()) {
            return None;
        }
        Some(InFlightGuard {
            engine: self.clone(),
            id: Some(id.to_string()),
        })
    }

    /// Removes every `pending_runs` entry `matches` accepts (given the run id
    /// it is keyed by), and releases each one's automation from `in_flight`.
    fn release_pending<F: Fn(&str, &PendingRun) -> bool>(&self, matches: F) {
        let mut pending = lock(&self.pending_runs);
        let settled: Vec<String> = pending
            .iter()
            .filter(|(run_id, p)| matches(run_id, p))
            .map(|(run_id, _)| run_id.clone())
            .collect();
        for run_id in settled {
            if let Some(p) = pending.remove(&run_id) {
                lock(&self.in_flight).remove(&p.automation_id);
            }
        }
    }

    /// Frees the in-flight mark of a queued run that never started, matched by queue id.
    /// Only `cancelled` and `failed` release it; `started` means the entry ran.
    fn release_pending_queue(&self, data: &Value) {
        let status = match DequeueReason::from_label(data["reason"].as_str().unwrap_or("")) {
            Some(DequeueReason::Cancelled) => AutomationRunStatus::Cancelled,
            Some(DequeueReason::Failed) => AutomationRunStatus::Failed,
            _ => return,
        }
        .as_str();
        let Some(queue_id) = data["queueId"].as_str() else {
            return;
        };
        let run_ids: Vec<String> = lock(&self.pending_runs)
            .iter()
            .filter(|(_, p)| p.queue_id.as_deref() == Some(queue_id))
            .map(|(run_id, _)| run_id.clone())
            .collect();
        for run_id in run_ids {
            let error = data["error"].as_str().map(str::to_string);
            self.settle_run(&run_id, status, error, None);
        }
        self.release_pending(|_, p| p.queue_id.as_deref() == Some(queue_id));
    }

    fn find_run(&self, run_id: &str) -> Option<AutomationRun> {
        let cached = lock(&self.runs).get(run_id).cloned();
        cached.or_else(|| self.latest_run(|r| r.id == run_id))
    }

    /// Records a still open run as ended with `status`; `None` when unknown or already closed.
    fn close_run(
        &self,
        run_id: &str,
        status: &str,
        error: Option<String>,
        restored: bool,
    ) -> Option<(AutomationRun, Option<Automation>)> {
        let _gate = lock(&self.settle_gate);
        let mut run = self.find_run(run_id)?;
        if run.ended_at.is_some() {
            return None;
        }
        let automation = self.get(&run.automation_id);
        run.status = status.to_string();
        run.ended_at = Some(now_iso());
        run.error = error.or(run.error);
        if let Some(a) = &automation {
            let delivery = delivery_trace(&a.delivery, &run.status, None);
            match run
                .trace
                .iter_mut()
                .rev()
                .find(|s| s.step == TraceStepKind::Delivery.as_str())
            {
                Some(step) => *step = delivery,
                None => run.trace.push(delivery),
            }
        }
        if restored {
            self.append_run(&run);
            let mut list = lock(&self.list);
            let latest = list.iter_mut().find(|a| {
                a.id == run.automation_id && a.last_run_at.as_ref() == Some(&run.started_at)
            });
            if let Some(a) = latest {
                a.last_status = Some(run.status.clone());
                self.persist_list(&list);
            }
        } else {
            self.record_run(&run);
        }
        Some((run, automation))
    }

    fn settle_run(
        &self,
        run_id: &str,
        status: &str,
        error: Option<String>,
        session: Option<&SessionRecord>,
    ) {
        if let Some((run, Some(a))) = self.close_run(run_id, status, error, false) {
            self.deliver(&a, &run, session, status);
        }
    }

    /// Settles the pending runs whose end no event will report any more. A queued run without
    /// a session record counts as gone only when `missing_is_gone`.
    fn reconcile_pending(&self, missing_is_gone: bool) {
        let pending: Vec<(String, Option<String>, Option<String>, bool)> = lock(&self.pending_runs)
            .iter()
            .map(|(run_id, p)| {
                let session = p.session_id.clone();
                (run_id.clone(), session, p.queue_id.clone(), p.restored)
            })
            .collect();
        for (run_id, session_id, queue_id, restored) in pending {
            let closed = self
                .find_run(&run_id)
                .is_some_and(|run| run.ended_at.is_some());
            if !closed {
                let Some(id) = session_id.as_deref().or(queue_id.as_deref()) else {
                    continue;
                };
                let session = self.sessions.get(id);
                let status = match session.as_ref().map(|record| record.status) {
                    Some(SessionStatus::Done) => AutomationRunStatus::Done.as_str(),
                    Some(SessionStatus::Cancelled) => AutomationRunStatus::Cancelled.as_str(),
                    Some(SessionStatus::Failed | SessionStatus::Orphaned) => {
                        AutomationRunStatus::Failed.as_str()
                    }
                    None if missing_is_gone && queue_id.is_some() => {
                        AutomationRunStatus::Cancelled.as_str()
                    }
                    _ => {
                        if missing_is_gone {
                            if let Some(p) = lock(&self.pending_runs).get_mut(&run_id) {
                                p.restored = false;
                            }
                        }
                        continue;
                    }
                };
                if self.sessions.is_relaunching(id) {
                    continue;
                }
                if restored {
                    self.close_run(&run_id, status, None, true);
                } else {
                    self.settle_run(&run_id, status, None, session.as_ref());
                }
            }
            self.release_pending(|pending_run_id, _| pending_run_id == run_id);
        }
    }

    /// Claims one of the [`MAX_CONCURRENT_RUNS`] run slots; `None` when all are taken.
    fn try_acquire_slot(&self) -> Option<RunSlot> {
        self.active_runs
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < MAX_CONCURRENT_RUNS).then_some(n + 1)
            })
            .ok()
            .map(|_| RunSlot(self.active_runs.clone()))
    }

    fn emit_skipped(&self, a: &Automation, trigger: &str, reason: &str) {
        self.bus.emit(
            AUTOMATION_SKIPPED_EVENT,
            payload_of(AutomationSkippedEvent {
                automation_id: &a.id,
                name: &a.name,
                trigger,
                skipped: reason,
            }),
        );
    }

    /// Claims the in-flight mark and a run slot of `id`, or says why the run is skipped.
    fn admit(self: &Arc<Self>, id: &str) -> Result<(InFlightGuard, RunSlot), &'static str> {
        let guard = self.try_mark_in_flight(id).ok_or(SKIPPED_ALREADY_RUNNING)?;
        let slot = self.try_acquire_slot().ok_or(SKIPPED_TOO_MANY_RUNS)?;
        Ok((guard, slot))
    }

    /// Runs an admitted automation, keeping its in-flight mark while what it started is live.
    fn run_admitted(
        &self,
        guard: InFlightGuard,
        id: &str,
        reason: &str,
        ctx: Value,
    ) -> anyhow::Result<AutomationRun> {
        let run = self.run_automation(id, reason, ctx)?;
        if run.status == AutomationRunStatus::Started.as_str() && self.settles_with_session(&run) {
            guard.keep_until_settled(&run);
            // A native run may have ended before the mark was kept.
            if let Some(native_id) = run.session_id.as_deref() {
                self.settle_native_run(native_id);
            }
        }
        Ok(run)
    }

    /// Runs an automation on the caller's thread under the scheduler's admission rules.
    /// A refused run is returned as `skipped` and is not recorded.
    pub fn run_now(
        self: &Arc<Self>,
        id: &str,
        reason: &str,
        ctx: Value,
    ) -> anyhow::Result<AutomationRun> {
        let a = self
            .get(id)
            .ok_or_else(|| anyhow!("automation not found"))?;
        match self.admit(&a.id) {
            Ok((guard, _slot)) => self.run_admitted(guard, &a.id, reason, ctx),
            Err(why) => {
                self.emit_skipped(&a, reason, why);
                let mut run = new_run(&a, reason);
                run.status = AutomationRunStatus::Skipped.as_str().to_string();
                run.note = Some(why.to_string());
                run.ended_at = Some(run.started_at.clone());
                Ok(run)
            }
        }
    }

    /// Runs an automation on its own thread, or emits `automation.skipped` and returns `false` when
    /// its previous run has not finished yet or [`MAX_CONCURRENT_RUNS`] runs are already executing.
    fn launch_due(self: &Arc<Self>, a: Automation, trigger: &'static str, ctx: Value) -> bool {
        let (guard, slot) = match self.admit(&a.id) {
            Ok(admitted) => admitted,
            Err(why) => {
                self.emit_skipped(&a, trigger, why);
                return false;
            }
        };
        let me = self.clone();
        thread::spawn(move || {
            let _slot = slot;
            if let Err(e) = me.run_admitted(guard, &a.id, trigger, ctx) {
                me.bus.emit(
                    EVENT_AUTOMATION_ERROR,
                    payload_of(AutomationErrorEvent {
                        automation_id: &a.id,
                        name: &a.name,
                        error: e.to_string(),
                    }),
                );
            }
        });
        true
    }

    fn ensure_writable(&self) -> anyhow::Result<()> {
        match &self.load_error {
            Some(error) => {
                anyhow::bail!("{AUTOMATIONS_FILE} cannot be read and is left untouched: {error}")
            }
            None => Ok(()),
        }
    }

    fn save_list(&self, list: &[Automation]) -> Result<(), StoreError> {
        save_document(&self.file, self.load_error.as_deref(), list)
    }

    /// [`Self::save_list`] for a background pass, which logs and goes on; a refused file was
    /// already reported at load.
    fn persist_list(&self, list: &[Automation]) {
        if self.load_error.is_some() {
            return;
        }
        if let Err(e) = self.save_list(list) {
            error!("cannot save automations: {e}");
        }
    }

    fn list_raw(&self) -> Vec<Automation> {
        lock(&self.list).clone()
    }

    pub fn list(&self) -> Vec<Automation> {
        let automations = self.list_raw();
        let next = lock(&self.next);
        automations
            .into_iter()
            .map(|mut a| {
                a.next_run_at = next.get(&a.id).copied().map(aidp_util::time::iso_millis);
                a
            })
            .collect()
    }

    pub fn get(&self, id: &str) -> Option<Automation> {
        lock(&self.list).iter().find(|a| a.id == id).cloned()
    }

    fn reschedule(&self, a: &Automation) {
        let due = if a.enabled {
            first_due(a, SystemClock.now_utc())
        } else {
            None
        };
        let mut next = lock(&self.next);
        match due {
            Some(t) => {
                next.insert(a.id.clone(), t);
            }
            None => {
                next.remove(&a.id);
            }
        }
    }

    /// Create or update from a JSON document (`id` present ⇒ update).
    pub fn upsert(&self, input: Value) -> anyhow::Result<Automation> {
        self.ensure_writable()?;
        let request: AutomationUpsert = lenient_body(&input);
        let id = request.id.filter(|s| !s.is_empty());
        let existing = id.as_deref().and_then(|i| self.get(i));
        let name = request
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| anyhow!("name is required"))?
            .to_string();
        let trigger: Trigger =
            serde_json::from_value(request.trigger).map_err(|e| anyhow!("invalid trigger: {e}"))?;
        let action: Action =
            serde_json::from_value(request.action).map_err(|e| anyhow!("invalid action: {e}"))?;
        let delivery: Option<Delivery> = match request.delivery {
            None | Some(Value::Null) => None,
            Some(v) => {
                Some(serde_json::from_value(v).map_err(|e| anyhow!("invalid delivery: {e}"))?)
            }
        };
        if matches!(&action, Action::Command { program, .. } if program.trim().is_empty()) {
            bail!(PROGRAM_REQUIRED);
        }
        if let Trigger::Cron { expr, .. } = &trigger {
            crate::cron::parse(expr).map_err(|e| anyhow!("invalid cron expression: {e}"))?;
        }
        refuse_unsupported(&trigger, &action, existing.as_ref())?;
        if let Trigger::At { iso } = &trigger {
            DateTime::parse_from_rfc3339(iso).map_err(|e| anyhow!("invalid date: {e}"))?;
        }
        let now = now_iso();
        let a = Automation {
            id: existing
                .as_ref()
                .map(|e| e.id.clone())
                .or(id)
                .unwrap_or_else(new_id),
            name,
            description: request.description.filter(|s| !s.is_empty()),
            enabled: request
                .enabled
                .or(existing.as_ref().map(|e| e.enabled))
                .unwrap_or(true),
            trigger,
            action,
            delivery,
            created_at: existing
                .as_ref()
                .map(|e| e.created_at.clone())
                .unwrap_or_else(|| now.clone()),
            updated_at: now,
            last_run_at: existing.as_ref().and_then(|e| e.last_run_at.clone()),
            last_status: existing.as_ref().and_then(|e| e.last_status.clone()),
            next_run_at: None,
            run_count: existing.as_ref().map(|e| e.run_count).unwrap_or(0),
        };
        {
            let mut l = lock(&self.list);
            let mut updated = l.clone();
            if let Some(pos) = updated.iter().position(|x| x.id == a.id) {
                updated[pos] = a.clone();
            } else {
                updated.push(a.clone());
            }
            self.save_list(&updated).map_err(CarriedError::new)?;
            *l = updated;
        }
        self.reschedule(&a);
        self.bus.emit(
            "automation.saved",
            payload_of(AutomationSavedEvent {
                automation_id: &a.id,
                name: &a.name,
                enabled: a.enabled,
            }),
        );
        Ok(a)
    }

    /// `Ok(false)` when there is nothing to delete; a failed save keeps the automation.
    pub fn delete(&self, id: &str) -> Result<bool, StoreError> {
        if self.ensure_writable().is_err() {
            return Ok(false);
        }
        let mut l = lock(&self.list);
        let mut updated = l.clone();
        updated.retain(|a| a.id != id);
        let removed = updated.len() != l.len();
        if removed {
            self.save_list(&updated)?;
            *l = updated;
        }
        drop(l);
        lock(&self.next).remove(id);
        Ok(removed)
    }

    pub fn list_runs(&self, automation_id: Option<&str>, limit: usize) -> Vec<AutomationRun> {
        self.with_run_log(|by_id| {
            let mut runs: Vec<&AutomationRun> = by_id
                .values()
                .filter(|r| automation_id.map(|a| r.automation_id == a).unwrap_or(true))
                .collect();
            runs.sort_by(|a, b| b.started_at.cmp(&a.started_at));
            runs.truncate(if limit == 0 { 50 } else { limit });
            runs.into_iter().cloned().collect()
        })
    }

    fn with_run_log<T>(&self, read: impl FnOnce(&HashMap<String, AutomationRun>) -> T) -> T {
        let mut log = lock(&self.run_log);
        read(log.get_or_insert_with(|| {
            read_jsonl::<AutomationRun>(&self.runs_file)
                .into_iter()
                .map(|r| (r.id.clone(), r))
                .collect()
        }))
    }

    /// The most recently started run `matches` accepts, cloning that one only.
    fn latest_run(&self, matches: impl Fn(&AutomationRun) -> bool) -> Option<AutomationRun> {
        self.with_run_log(|by_id| {
            by_id
                .values()
                .filter(|run| matches(run))
                .max_by(|a, b| a.started_at.cmp(&b.started_at))
                .cloned()
        })
    }

    fn append_run(&self, run: &AutomationRun) {
        lock(&self.runs).insert(run.id.clone(), run.clone());
        let mut log = lock(&self.run_log);
        append_jsonl(&self.runs_file, run);
        if let Some(by_id) = log.as_mut() {
            by_id.insert(run.id.clone(), run.clone());
        }
    }

    fn record_run(&self, run: &AutomationRun) {
        self.append_run(run);
        let mut l = lock(&self.list);
        if let Some(a) = l.iter_mut().find(|a| a.id == run.automation_id) {
            a.last_run_at = Some(run.started_at.clone());
            a.last_status = Some(run.status.clone());
            self.persist_list(&l);
        }
    }

    /// The 5-hour window is the real budget on a Max subscription.
    fn utilization_block(&self, limit: Option<f64>) -> Option<String> {
        let default_max = std::env::var(aidp_util::env::MAX_UTILIZATION_ENV)
            .ok()
            .and_then(|v| v.parse::<f64>().ok())
            .or_else(|| {
                aidp_gateway_sessions::general_settings::automation_max_utilization(
                    &aidp_gateway_sessions::general_settings::stored(),
                )
            })
            .unwrap_or(0.9);
        let max = limit.unwrap_or(default_max).clamp(0.0, 1.0);
        let rl = self.sessions.rate_limit()?;
        let w = rl.five_hour?;
        if !w.is_saturated(max, SystemClock.now_utc().timestamp()) {
            return None;
        }
        let reset = DateTime::<Utc>::from_timestamp(w.resets_at, 0)
            .map(aidp_util::time::iso_millis)
            .unwrap_or_else(|| "?".into());
        Some(format!(
            "5h window at {}% ≥ {}% (resets {reset})",
            (w.utilization * 100.0).round(),
            (max * 100.0).round()
        ))
    }

    pub fn run_automation(
        &self,
        id: &str,
        reason: &str,
        ctx: Value,
    ) -> anyhow::Result<AutomationRun> {
        let a = self
            .get(id)
            .ok_or_else(|| anyhow!("automation not found"))?;
        let mut run = new_run(&a, reason);
        self.count_run(&a.id);
        let mut rctx = if ctx.is_object() { ctx } else { json!({}) };
        stamp_context(&mut rctx, &a, &run.started_at);
        if reason == REASON_EVENT {
            run.chain_depth = Some(self.next_chain_depth(&rctx["payload"])).filter(|d| *d > 0);
        }

        run.trace.push(trigger_step(reason));
        self.run_action(&a, reason, &rctx, &mut run);
        trace_run_delivery(&a, &mut run);

        self.record_run(&run);
        self.announce_run(&a, &run, reason);
        Ok(run)
    }

    fn count_run(&self, id: &str) {
        let mut l = lock(&self.list);
        if let Some(x) = l.iter_mut().find(|x| x.id == id) {
            x.run_count += 1;
        }
    }

    /// Performs the action of `a`; an error fails the run.
    fn run_action(&self, a: &Automation, reason: &str, rctx: &Value, run: &mut AutomationRun) {
        let outcome = match &a.action {
            Action::Launch { .. } | Action::Prompt { .. } => self.launch_step(a, reason, rctx, run),
            Action::Webhook { .. } => webhook_step(&a.action, rctx, run),
            Action::Command { .. } => {
                command_step(a, rctx, run);
                Ok(())
            }
            Action::NoOp => {
                trace_without_session(&a.action, rctx, run);
                run.status = AutomationRunStatus::Done.as_str().to_string();
                run.ended_at = Some(now_iso());
                Ok(())
            }
        };
        if let Err(e) = outcome {
            run.status = AutomationRunStatus::Failed.as_str().to_string();
            run.error = Some(e.to_string());
            run.ended_at = Some(now_iso());
        }
    }

    /// Emits `automation.run`, and delivers the outcome of a run that is already over.
    fn announce_run(&self, a: &Automation, run: &AutomationRun, reason: &str) {
        self.bus.emit(
            "automation.run",
            payload_of(AutomationRunEvent {
                automation_id: &a.id,
                name: &a.name,
                run_id: &run.id,
                status: &run.status,
                reason,
                session_id: run.session_id.as_deref(),
                note: run.note.as_deref(),
            }),
        );
        if run.status != AutomationRunStatus::Started.as_str() {
            self.deliver(a, run, None, &run.status);
        }
    }

    /// The guardrail step of a session action, and why the 5h window blocks it if it does.
    fn guardrail(&self, options: &LaunchOptions) -> (TraceStep, Option<String>) {
        let blocked = self.utilization_block(options.max_utilization);
        let outcome = match blocked {
            Some(_) => TraceOutcome::Blocked,
            None => TraceOutcome::Passed,
        };
        let step = trace_step(
            TraceStepKind::Guardrail.as_str(),
            outcome.as_str(),
            blocked.clone(),
            Value::Null,
        );
        (step, blocked)
    }

    /// Starts the session or the native run of a `launch` or `prompt` action, unless the 5h window
    /// is too full.
    fn launch_step(
        &self,
        a: &Automation,
        reason: &str,
        rctx: &Value,
        run: &mut AutomationRun,
    ) -> anyhow::Result<()> {
        let (Action::Launch { options, .. } | Action::Prompt { options, .. }) = &a.action else {
            return Ok(());
        };
        let (step, blocked) = self.guardrail(options);
        run.trace.push(step);
        if let Some(why) = blocked {
            run.status = AutomationRunStatus::Skipped.as_str().to_string();
            run.note = Some(why);
            run.ended_at = Some(now_iso());
            return Ok(());
        }
        run.trace.push(render_action_trace(&a.action, rctx));
        let Some((base, autonomous)) = action_request(&a.action, rctx) else {
            return Ok(());
        };
        let req = automation_start_request(base, reason, a, &run.id);
        let launch = self.launch(req, autonomous)?;
        match launch {
            LaunchedRun::Native { run_id } => {
                run.session_id = Some(run_id);
            }
            LaunchedRun::Session(Launch::Started(rec)) => {
                run.session_id = Some(rec.id);
            }
            LaunchedRun::Session(Launch::Queued(q)) => {
                run.queue_id = Some(q.id.clone());
                run.note = Some("queued behind a running session on this project".to_string());
            }
        }
        Ok(())
    }

    /// Dry-run: replays the trigger with `payload` and returns the five-step trace.
    /// It starts, sends and records nothing; the guardrail reads the real 5h window.
    pub fn test_automation(&self, id: &str, payload: Value) -> anyhow::Result<Value> {
        let a = self
            .get(id)
            .ok_or_else(|| anyhow!("automation not found"))?;
        let now = now_iso();
        let event = payload.get("event").cloned();
        let mut rctx = dry_run_context(&a, payload);
        stamp_context(&mut rctx, &a, &now);

        let mut trace: Vec<TraceStep> = vec![trigger_step("test")];

        let mut would_run = true;
        let mut status = "would-run".to_string();

        let (filter, passes) = dry_run_filter(&a.trigger, event.as_ref());
        trace.push(filter);
        if !passes {
            would_run = false;
            status = "filtered".to_string();
        }

        match &a.action {
            Action::Launch { options, .. } | Action::Prompt { options, .. } => {
                let (step, blocked) = self.guardrail(options);
                trace.push(step);
                if blocked.is_some() && would_run {
                    would_run = false;
                    status = AutomationRunStatus::Skipped.as_str().to_string();
                }
            }
            _ => trace.push(no_session_step()),
        }

        trace.push(render_action_trace(&a.action, &rctx));

        let outcome_for_delivery = if would_run {
            AutomationRunStatus::Done.as_str()
        } else {
            status.as_str()
        };
        trace.push(delivery_trace(
            &a.delivery,
            outcome_for_delivery,
            Some("hypothetical: dry-run, nothing sent"),
        ));

        Ok(payload_of(AutomationDryRun {
            automation_id: &a.id,
            name: &a.name,
            dry_run: true,
            would_run,
            status,
            trace,
        }))
    }

    fn deliver(
        &self,
        a: &Automation,
        run: &AutomationRun,
        session: Option<&SessionRecord>,
        outcome: &str,
    ) {
        let DeliveryDecision::Send(url) = delivery_decision(a.delivery.as_ref(), outcome) else {
            return;
        };
        let text = match session {
            Some(s) => {
                let mut t = format!(
                    "[aidp] {} — {} on {} → {}",
                    a.name,
                    s.template_id
                        .clone()
                        .unwrap_or_else(|| TEMPLATE_LABEL_PROMPT.to_string()),
                    s.project_name,
                    outcome
                );
                if let Some(u) = &s.usage {
                    t.push_str(&format!(" ({}k tokens)", u.total() / 1000));
                }
                if outcome == OUTCOME_QUESTION {
                    if let Some(q) = &s.pending_question {
                        let qs: Vec<String> = q
                            .questions
                            .as_array()
                            .map(|all| {
                                all.iter()
                                    .filter_map(|asked| match QuestionText::of(asked).question {
                                        Value::String(text) => Some(text),
                                        _ => None,
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        t.push('\n');
                        t.push_str(&qs.join(" | "));
                    }
                } else if let Some(lt) = &s.last_text {
                    t.push('\n');
                    t.push_str(head(lt, 300));
                }
                t
            }
            None => format!(
                "[aidp] {} → {}{}",
                a.name,
                outcome,
                run.error
                    .as_ref()
                    .or(run.note.as_ref())
                    .map(|e| format!(": {e}"))
                    .unwrap_or_default()
            ),
        };
        let body = json!({
            "text": text, "outcome": outcome,
            "automation": { "id": a.id, "name": a.name },
            "run": run, "session": session,
        });
        let delivery = OutgoingDelivery {
            automation_id: a.id.clone(),
            name: a.name.clone(),
            url: url.to_string(),
            body,
        };
        let unsent = match lock(&self.outbox).as_ref() {
            Some(outbox) => outbox.send(delivery).err().map(|refused| refused.0),
            None => Some(delivery),
        };
        if let Some(delivery) = unsent {
            post_delivery(&self.bus, &delivery);
        }
    }

    fn on_bus_event(self: &Arc<Self>, ev: &Value) {
        let ty = ev["type"].as_str().unwrap_or("");
        let data = &ev["data"];

        if ty == EVENT_RUN_ENDED {
            if let Some(native_id) = data["runId"].as_str() {
                self.settle_native_run(native_id);
            }
        }

        if let Some(run_id) = data["automationRunId"].as_str() {
            self.follow_run_session(run_id, ty, data);
        }

        if ty == SESSION_DEQUEUED_EVENT {
            self.release_pending_queue(data);
        }

        if !ty.starts_with(AUTOMATION_EVENT_PREFIX) {
            self.fire_event_triggers(ty, ev);
        }
    }

    /// Settles run `run_id` when its session ended, or delivers the question it asked.
    fn follow_run_session(&self, run_id: &str, ty: &str, data: &Value) {
        let session = || {
            data["sessionId"]
                .as_str()
                .and_then(|id| self.sessions.get(id))
        };
        if ty == EVENT_SESSION_ENDED && data[SESSION_RELAUNCHING_KEY] != true {
            let ended = data["status"]
                .as_str()
                .and_then(AutomationRunStatus::from_label);
            let status = match ended {
                Some(AutomationRunStatus::Done) => AutomationRunStatus::Done,
                Some(AutomationRunStatus::Cancelled) => AutomationRunStatus::Cancelled,
                _ => AutomationRunStatus::Failed,
            }
            .as_str();
            self.settle_run(run_id, status, None, session().as_ref());
            self.release_pending(|pending_run_id, _| pending_run_id == run_id);
        } else if ty == SESSION_QUESTION_EVENT {
            let a = data["automationId"].as_str().and_then(|id| self.get(id));
            if let (Some(run), Some(a)) = (self.find_run(run_id), a) {
                self.deliver(&a, &run, session().as_ref(), OUTCOME_QUESTION);
            }
        }
    }

    /// Launches every enabled event automation the event `ev` matches.
    fn fire_event_triggers(self: &Arc<Self>, ty: &str, ev: &Value) {
        let data = &ev["data"];
        let candidates: Vec<Automation> = lock(&self.list)
            .iter()
            .filter(|a| a.enabled && matches!(a.trigger, Trigger::Event { .. }))
            .cloned()
            .collect();
        for a in candidates {
            if data["automationId"].as_str() == Some(a.id.as_str()) {
                continue;
            }
            if event_trigger_matches(&a.trigger, ty, data).is_err() {
                continue;
            }
            if self.next_chain_depth(data) > MAX_EVENT_CHAIN_DEPTH {
                self.emit_skipped(&a, REASON_EVENT, "event chain too deep");
                continue;
            }
            self.launch_due(a, REASON_EVENT, event_context(ev));
        }
    }

    /// The depth of a run started by the event `data`: one more than the run it comes from, `0`
    /// when no automation led to it.
    fn next_chain_depth(&self, data: &Value) -> u32 {
        let run_id = data["automationRunId"].as_str();
        let started: Vec<&str> = [&data["sessionId"], &data["runId"], &data["origin"]["ref"]]
            .into_iter()
            .filter_map(Value::as_str)
            .collect();
        if run_id.is_none() && started.is_empty() {
            return 0;
        }
        self.latest_run(|run| {
            run_id == Some(run.id.as_str())
                || run
                    .session_id
                    .as_deref()
                    .is_some_and(|id| started.contains(&id))
        })
        .map_or(0, |run| run.chain_depth.unwrap_or(0) + 1)
    }

    pub fn handle_webhook(
        self: &Arc<Self>,
        automation_id: &str,
        payload: Value,
    ) -> anyhow::Result<AutomationRun> {
        let a = self
            .get(automation_id)
            .filter(|a| matches!(a.trigger, Trigger::Webhook));
        let a = a.ok_or_else(|| anyhow!("no webhook automation with this id"))?;
        if !a.enabled {
            bail!("automation disabled");
        }
        self.bus.emit(
            "webhook.received",
            json!({ "automationId": a.id, "name": a.name }),
        );
        self.run_now(&a.id, "webhook", json!({ "payload": payload }))
    }

    /// Handles a GitHub webhook delivery: emits `github.<event>` on the bus.
    pub fn handle_github(&self, event: &str, payload: &Value) {
        let s = |v: Option<&Value>| v.and_then(|x| x.as_str()).map(|x| x.to_string());
        let repo = s(payload.pointer("/repository/name")).unwrap_or_default();
        let full = s(payload.pointer("/repository/full_name")).unwrap_or_else(|| repo.clone());
        let action = s(payload.get("action")).unwrap_or_default();
        let pr = payload
            .pointer("/pull_request/number")
            .or_else(|| payload.pointer("/issue/number"))
            .or_else(|| payload.pointer("/check_run/pull_requests/0/number"))
            .or_else(|| payload.pointer("/check_suite/pull_requests/0/number"))
            .or_else(|| payload.pointer("/workflow_run/pull_requests/0/number"))
            .and_then(|v| v.as_u64());
        let title = s(payload
            .pointer("/pull_request/title")
            .or_else(|| payload.pointer("/issue/title"))
            .or_else(|| payload.pointer("/workflow_run/name"))
            .or_else(|| payload.pointer("/check_run/name"))
            .or_else(|| payload.pointer("/check_suite/app/name"))
            .or_else(|| payload.get("context")));
        let conclusion = s(payload
            .pointer("/check_run/conclusion")
            .or_else(|| payload.pointer("/check_suite/conclusion"))
            .or_else(|| payload.pointer("/workflow_run/conclusion"))
            .or_else(|| payload.get("state")));
        let url = s(payload
            .pointer("/pull_request/html_url")
            .or_else(|| payload.pointer("/comment/html_url"))
            .or_else(|| payload.pointer("/check_run/html_url"))
            .or_else(|| payload.pointer("/workflow_run/html_url")));
        let project = self.projects.get(&repo);
        let relevant = match event {
            "pull_request" => matches!(
                action.as_str(),
                "opened" | "synchronize" | "reopened" | "ready_for_review" | "edited"
            ),
            "pull_request_review"
            | "pull_request_review_comment"
            | "pull_request_review_thread" => true,
            "issue_comment" => payload.pointer("/issue/pull_request").is_some(),
            "check_run" | "check_suite" | "workflow_run" => action == "completed",
            "status" => matches!(
                conclusion.as_deref(),
                Some("failure") | Some("error") | Some("success")
            ),
            _ => false,
        };
        let data = json!({
            "event": event, "action": action, "repo": full, "pr": pr, "title": title,
            "conclusion": conclusion, "sender": s(payload.pointer("/sender/login")), "url": url,
            "projectId": project.as_ref().map(|p| p.id.clone()),
            "projectName": project.as_ref().map(|p| p.name.clone()),
            "relevant": relevant,
        });
        self.bus
            .emit(&format!("{GITHUB_EVENT_PREFIX}{event}"), data);
    }
}

/// The launch a `launch` or `prompt` action asks for, and whether it runs alone.
fn action_request(action: &Action, rctx: &Value) -> Option<(StartRequest, bool)> {
    match action {
        Action::Launch {
            autonomous,
            project_id,
            engine,
            template_id,
            target,
            inputs,
            options,
            context_from,
        } => {
            let pid = render(project_id, rctx);
            let request = StartRequest {
                project_id: if pid.is_empty() {
                    project_id.clone()
                } else {
                    pid
                },
                engine: engine.clone(),
                template_id: Some(render(template_id, rctx)),
                target: target.as_ref().map(|t| render(t, rctx)),
                inputs: render_map(inputs, rctx),
                permission_mode: Some(options.permission_mode()),
                model: options.model.clone(),
                effort: options.effort.clone(),
                provider: options.provider.clone(),
                max_budget_usd: options.max_budget_usd,
                context_from: context_from
                    .as_ref()
                    .map(|c| render(c, rctx))
                    .filter(|c| !c.trim().is_empty()),
                ..Default::default()
            };
            Some((request, *autonomous))
        }
        Action::Prompt {
            project_id,
            prompt,
            options,
        } => Some((
            StartRequest {
                project_id: project_id.clone(),
                engine: Some(ENGINE_PROMPT.to_string()),
                prompt: Some(render(prompt, rctx)),
                permission_mode: Some(options.permission_mode()),
                model: options.model.clone(),
                effort: options.effort.clone(),
                provider: options.provider.clone(),
                max_budget_usd: options.max_budget_usd,
                ..Default::default()
            },
            false,
        )),
        Action::Webhook { .. } | Action::Command { .. } | Action::NoOp => None,
    }
}

/// Traces an action that starts no session: no guardrail applies to it.
fn trace_without_session(action: &Action, rctx: &Value, run: &mut AutomationRun) {
    run.trace.push(no_session_step());
    run.trace.push(render_action_trace(action, rctx));
}

/// Calls the URL of a `webhook` action; an answer other than a success fails the run.
fn webhook_step(action: &Action, rctx: &Value, run: &mut AutomationRun) -> anyhow::Result<()> {
    let Action::Webhook {
        url,
        method,
        body,
        headers,
    } = action
    else {
        return Ok(());
    };
    trace_without_session(action, rctx, run);
    let u = render(url, rctx);
    let lowered = u.trim_start().to_ascii_lowercase();
    if !lowered.starts_with(HTTP_SCHEME) && !lowered.starts_with(HTTPS_SCHEME) {
        bail!("webhook url scheme must be http or https");
    }
    let mut r = match HttpMethod::parse(method.as_deref()) {
        Some(HttpMethod::Put) => crate::net::agent().put(&u),
        Some(HttpMethod::Post) => crate::net::agent().post(&u),
        None => bail!(WEBHOOK_METHOD_REFUSED),
    };
    r = r.set(CONTENT_TYPE, APPLICATION_JSON);
    if let Some(h) = headers {
        for (k, v) in h {
            r = r.set(k, v);
        }
    }
    let payload = body
        .as_ref()
        .map(|b| render(b, rctx))
        .unwrap_or_else(|| rctx.to_string());
    match r.send_string(&payload) {
        Ok(resp) => {
            run.status = AutomationRunStatus::Done.as_str().to_string();
            run.note = Some(format!("HTTP {}", resp.status()));
        }
        Err(ureq::Error::Status(code, _)) => {
            run.status = AutomationRunStatus::Failed.as_str().to_string();
            run.note = Some(format!("HTTP {code}"));
        }
        Err(e) => {
            run.status = AutomationRunStatus::Failed.as_str().to_string();
            run.error = Some(aidp_integrations::redact_url_in(&e.to_string(), &u));
        }
    }
    run.ended_at = Some(now_iso());
    Ok(())
}

/// Refuses a newly set field the engine cannot honour. A value already stored is kept, so that
/// the automation can still be edited or disabled.
fn refuse_unsupported(
    trigger: &Trigger,
    action: &Action,
    existing: Option<&Automation>,
) -> Result<(), ApiRefusal> {
    let refused = |message: &str| ApiRefusal {
        status: ApiStatus::BadRequest,
        message: message.to_string(),
    };
    let timezone = |trigger: &Trigger| match trigger {
        Trigger::Cron { timezone, .. } => timezone.clone().filter(|zone| !zone.is_empty()),
        _ => None,
    };
    let method = |action: &Action| match action {
        Action::Webhook { method, .. } => method.clone(),
        _ => None,
    };
    let new_timezone = timezone(trigger);
    if new_timezone.is_some() && new_timezone != existing.and_then(|a| timezone(&a.trigger)) {
        return Err(refused(
            "cron timezone is not supported: the expression runs in the daemon's local time",
        ));
    }
    let new_method = method(action);
    if HttpMethod::parse(new_method.as_deref()).is_none()
        && new_method != existing.and_then(|a| method(&a.action))
    {
        return Err(refused(WEBHOOK_METHOD_REFUSED));
    }
    Ok(())
}

/// Runs the program of a `command` action to its end.
fn command_step(a: &Automation, rctx: &Value, run: &mut AutomationRun) {
    let Action::Command {
        program,
        args,
        cwd,
        timeout_seconds,
        env,
    } = &a.action
    else {
        return;
    };
    trace_without_session(&a.action, rctx, run);
    let result = run_command(&CommandInvocation {
        program,
        args,
        cwd: cwd.as_deref(),
        env: env.as_ref(),
        timeout: StdDuration::from_secs(timeout_seconds.unwrap_or(DEFAULT_TIMEOUT_SECONDS)),
        automation_id: &a.id,
        run_id: &run.id,
        context: &rctx.to_string(),
    });
    match result.exit {
        CommandExit::Code(0) => run.status = AutomationRunStatus::Done.as_str().to_string(),
        CommandExit::Code(code) => {
            run.status = AutomationRunStatus::Failed.as_str().to_string();
            run.error = Some(exit_code_error(code));
        }
        CommandExit::TimedOut => {
            run.status = AutomationRunStatus::Failed.as_str().to_string();
            run.error = Some(timeout_error(
                timeout_seconds.unwrap_or(DEFAULT_TIMEOUT_SECONDS),
            ));
        }
        CommandExit::Failed(error) => {
            run.status = AutomationRunStatus::Failed.as_str().to_string();
            run.error = Some(error);
        }
    }
    run.note = Some(result.output_tail).filter(|note| !note.is_empty());
    run.ended_at = Some(now_iso());
}

#[cfg(test)]
#[path = "../tests/unit/automations_tests.rs"]
mod automations_tests;
