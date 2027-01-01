//! `gh.workflow_run`: `aidp gh workflow-run` as a flow action.

use super::placeholders;
use super::registry::{FlowAction, SubprocessAction};
use aidp_flows::ActionOutcome;
use aidp_gateway_base::models::action_context::ActionContext;
use aidp_gateway_base::models::constants::flow_actions::*;
use aidp_util::time::SECONDS_PER_MINUTE;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

#[cfg(test)]
#[path = "../../tests/unit/workflow_run_action_tests.rs"]
mod tests;

/// Launches `with.workflow` on `with.ref` (else the ticket's branch, else `main`), waits up to
/// `with.timeout_minutes` (default 90) and downloads `with.artifact` when named. A run that ends in
/// failure is an ordinary output (`passed: false`); a run never found or never finished is a
/// technical error.
pub struct WorkflowRunAction;

fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn present(with: &BTreeMap<String, Value>, key: &str) -> bool {
    with.get(key).is_some_and(|value| match value {
        Value::Null => false,
        Value::String(text) => !text.trim().is_empty(),
        _ => true,
    })
}

/// Minutes to wait: `with.timeout_minutes` as a number or a numeric text, else the default.
pub fn timeout_minutes(with: &BTreeMap<String, Value>) -> u64 {
    match with.get(WITH_TIMEOUT_MINUTES) {
        Some(Value::Number(number)) => number.as_u64(),
        Some(Value::String(text)) => text.trim().parse().ok(),
        _ => None,
    }
    .unwrap_or(WORKFLOW_RUN_DEFAULT_MINUTES)
}

impl WorkflowRunAction {
    /// The verb line and the `with` it fills: every `KEY=VALUE` input travels as a placeholder
    /// `{input_N}`, so braces inside the values stay.
    fn command(with: &BTreeMap<String, Value>) -> (SubprocessAction, BTreeMap<String, Value>) {
        let mut with = with.clone();
        let mut args = vec![
            VERB_GH.to_string(),
            "workflow-run".to_string(),
            "--workflow".to_string(),
            placeholders::wrap(WITH_WORKFLOW),
        ];
        let optional = [
            ("--repo", WITH_REPO),
            ("--artifact", "artifact"),
            ("--run-dir", WITH_RUN_DIR),
        ];
        let reference = ["ref", WITH_BRANCH]
            .into_iter()
            .find(|key| present(&with, key));
        if let Some(key) = reference {
            args.push("--ref".to_string());
            args.push(placeholders::wrap(key));
        }
        for (flag, key) in optional {
            if present(&with, key) {
                args.push(flag.to_string());
                args.push(placeholders::wrap(key));
            }
        }
        if let Some(Value::Object(inputs)) = with.get("inputs").cloned() {
            for (index, (name, value)) in inputs.iter().enumerate() {
                let key = format!("input_{index}");
                with.insert(
                    key.clone(),
                    Value::String(format!("{name}={}", text_of(value))),
                );
                args.push("--input".to_string());
                args.push(placeholders::wrap(&key));
            }
        }
        let minutes = timeout_minutes(&with);
        with.insert(WITH_TIMEOUT_MINUTES.to_string(), Value::from(minutes));
        args.push("--timeout-minutes".to_string());
        args.push(placeholders::wrap(WITH_TIMEOUT_MINUTES));
        let wait = Duration::from_secs(
            minutes.saturating_mul(SECONDS_PER_MINUTE) + WORKFLOW_RUN_MARGIN_SECONDS,
        );
        (SubprocessAction::new(args).timeout(wait), with)
    }
}

impl FlowAction for WorkflowRunAction {
    fn placeholders(&self) -> Vec<String> {
        [WITH_WORKFLOW, WITH_REPO, WITH_BRANCH]
            .map(str::to_string)
            .to_vec()
    }

    fn run(&self, context: &ActionContext<'_>, with: &BTreeMap<String, Value>) -> ActionOutcome {
        let (command, with) = Self::command(with);
        command.run(context, &with)
    }
}
