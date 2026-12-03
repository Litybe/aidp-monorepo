//! `review.decide`: the decision table applied to the findings of a review, without an agent.

use super::registry::{ActionContext, FlowAction, SubprocessAction};
use crate::models::constants::flow_actions::{
    PLACEHOLDER_PR_ARG, REVIEW_VERDICT_DONE, VERB_GH, VERB_GH_PR_POLICY, WITH_REVIEW,
};
use crate::models::constants::review_decide::*;
use crate::models::enums::ReviewDecision;
use aidp_flows::ActionOutcome;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[cfg(test)]
#[path = "../../tests/unit/review_decide_tests.rs"]
mod tests;

/// `review.decide`: `with.findings` (a list, or the path of a findings file), `with.category`
/// (for findings without one) and `with.review` (the verdict). The table is the `decisions` section of the
/// approvals policy of the repository, read through `aidp gh pr-policy` on the run's pull request (a few `gh`
/// calls per run of the action, no cache); any failure to read it gives an empty table, so everything asks.
/// Outputs `action`, `fix_ids` and `review`.
pub struct ReviewDecideAction;

impl ReviewDecideAction {
    fn command() -> SubprocessAction {
        SubprocessAction::new([VERB_GH, VERB_GH_PR_POLICY, PLACEHOLDER_PR_ARG])
    }
}

/// The table of the `pr-policy` outputs; empty when the read failed or the policy has none.
fn table_of(outcome: ActionOutcome) -> BTreeMap<String, String> {
    let ActionOutcome::Ok(outputs) = outcome else {
        return BTreeMap::new();
    };
    outputs
        .get(POLICY_DECISIONS_KEY)
        .and_then(Value::as_object)
        .map(|cells| {
            cells
                .iter()
                .filter_map(|(cell, action)| Some((cell.clone(), action.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

impl FlowAction for ReviewDecideAction {
    fn placeholders(&self) -> Vec<String> {
        Self::command().placeholders()
    }

    fn run(&self, context: &ActionContext<'_>, with: &BTreeMap<String, Value>) -> ActionOutcome {
        let table = table_of(Self::command().run(context, with));
        ActionOutcome::Ok(decide(with, &table))
    }
}

fn load_findings(with: &BTreeMap<String, Value>) -> Option<Vec<Value>> {
    let value = match with.get(WITH_FINDINGS)? {
        Value::String(path) => {
            serde_json::from_str(&aidp_core::text::read_text_lenient(path).ok()?).ok()?
        }
        other => other.clone(),
    };
    match value {
        Value::Array(items) => Some(items),
        Value::Object(map) => map.get(FINDINGS_LIST_KEY)?.as_array().cloned(),
        _ => None,
    }
}

fn text_of<'a>(finding: &'a Value, key: &str) -> Option<&'a str> {
    finding.get(key).and_then(Value::as_str)
}

fn decision_of(
    finding: &Value,
    with: &BTreeMap<String, Value>,
    table: &BTreeMap<String, String>,
) -> ReviewDecision {
    let category = text_of(finding, FINDING_CATEGORY_KEY)
        .or_else(|| with.get(WITH_DEFAULT_CATEGORY).and_then(Value::as_str));
    let severity = text_of(finding, FINDING_SEVERITY_KEY);
    let (Some(category), Some(severity)) = (category, severity) else {
        return ReviewDecision::Ask;
    };
    let cell = format!("{category}{TABLE_KEY_SEPARATOR}{severity}");
    table
        .get(&cell)
        .and_then(|action| ReviewDecision::parse(action))
        .unwrap_or(ReviewDecision::Ask)
}

fn id_of(finding: &Value) -> Option<String> {
    match finding.get(FINDING_ID_KEY)? {
        Value::String(id) => Some(id.clone()),
        Value::Number(id) => Some(id.to_string()),
        _ => None,
    }
}

/// The most cautious decision of the findings; any unreadable input asks. The `review` output is
/// `done` when every finding is accepted, else the verdict given.
pub fn decide(
    with: &BTreeMap<String, Value>,
    table: &BTreeMap<String, String>,
) -> BTreeMap<String, Value> {
    let verdict = with
        .get(WITH_REVIEW)
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (action, fix_ids, review) = match load_findings(with) {
        None => (ReviewDecision::Ask, Vec::new(), verdict),
        Some(findings) => {
            let decisions: Vec<ReviewDecision> = findings
                .iter()
                .map(|finding| decision_of(finding, with, table))
                .collect();
            let action = decisions
                .iter()
                .copied()
                .max()
                .unwrap_or(ReviewDecision::Accept);
            let fix_ids = findings
                .iter()
                .zip(&decisions)
                .filter(|(_, decision)| **decision == ReviewDecision::Fix)
                .filter_map(|(finding, _)| id_of(finding))
                .collect();
            let all_accepted = action == ReviewDecision::Accept && !findings.is_empty();
            let review = if all_accepted {
                REVIEW_VERDICT_DONE
            } else {
                verdict
            };
            (action, fix_ids, review)
        }
    };
    BTreeMap::from([
        (OUTPUT_ACTION.to_string(), json!(action.as_str())),
        (
            OUTPUT_FIX_IDS.to_string(),
            json!(fix_ids.join(FIX_IDS_SEPARATOR)),
        ),
        (OUTPUT_REVIEW.to_string(), json!(review)),
    ])
}
