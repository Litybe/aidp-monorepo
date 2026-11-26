//! The approval a merge needs: a `human` step of the run answered `approve`, or the approvals
//! policy of the repository allowing the merge of the commit it read.

use crate::model::{FlowDef, FlowState, Step, StepKind, StepStatus};
use crate::models::constants::merge::{
    DEFAULT_BRANCH_NAMES, GITHUB_BASE_BRANCH, OUTPUT_AUTO_MERGE, OUTPUT_DECISION, OUTPUT_HEAD_SHA,
    POLICY_ACTION, TICKET_GITHUB,
};
use crate::models::enums::HumanDecision;
use serde_json::Value;
use std::collections::BTreeSet;

fn collect_human_ids<'a>(steps: &'a [Step], ids: &mut BTreeSet<&'a str>) {
    for step in steps {
        if step.kind == StepKind::Human {
            ids.insert(step.id.as_str());
        }
        collect_human_ids(&step.body, ids);
    }
}

fn human_ids(def: &FlowDef) -> BTreeSet<&str> {
    let mut ids = BTreeSet::new();
    collect_human_ids(&def.steps, &mut ids);
    for block in def.blocks.values() {
        collect_human_ids(block, &mut ids);
    }
    ids
}

/// True when a `human` step of the run ended `done` on an explicit `approve` decision. A skipped,
/// rejected, marked-passed or merely clicked step never counts.
pub fn holds_human_approval(state: &FlowState) -> bool {
    let ids = human_ids(&state.def);
    state.steps.iter().any(|(rid, row)| {
        let id = rid.rsplit('/').next().unwrap_or(rid);
        ids.contains(id)
            && row.status == StepStatus::Done
            && row.outputs.get(OUTPUT_DECISION).and_then(Value::as_str)
                == Some(HumanDecision::Approve.as_str())
    })
}

/// True when the run's pull request targets the default branch: its ticket names no other base
/// branch (a bug ticket names its parent's branch).
pub fn merge_targets_default_branch(state: &FlowState) -> bool {
    state
        .ticket
        .get(TICKET_GITHUB)
        .and_then(|github| github.get(GITHUB_BASE_BRANCH))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|base| !base.is_empty())
        .is_none_or(|base| DEFAULT_BRANCH_NAMES.contains(&base))
}

fn collect_policy_ids<'a>(steps: &'a [Step], ids: &mut BTreeSet<&'a str>) {
    for step in steps {
        if step.kind == StepKind::Action && step.use_.as_deref() == Some(POLICY_ACTION) {
            ids.insert(step.id.as_str());
        }
        collect_policy_ids(&step.body, ids);
    }
}

/// The commit the approvals policy allowed the merge of. Every `approvals.check` step that ran
/// must have answered `auto_merge: true` on the same commit; a skipped or forced step never counts.
pub fn policy_approved_sha(state: &FlowState) -> Option<String> {
    let mut ids = BTreeSet::new();
    collect_policy_ids(&state.def.steps, &mut ids);
    for block in state.def.blocks.values() {
        collect_policy_ids(block, &mut ids);
    }
    let mut approved: Option<&str> = None;
    for (rid, row) in &state.steps {
        let id = rid.rsplit('/').next().unwrap_or(rid);
        if !ids.contains(id) || row.status != StepStatus::Done {
            continue;
        }
        let sha = row
            .outputs
            .get(OUTPUT_HEAD_SHA)
            .and_then(Value::as_str)
            .unwrap_or_default();
        let allowed = row.outputs.get(OUTPUT_AUTO_MERGE).and_then(Value::as_bool) == Some(true);
        if !allowed || sha.is_empty() || approved.is_some_and(|known| known != sha) {
            return None;
        }
        approved = Some(sha);
    }
    approved.map(str::to_string)
}

/// The commit a merge into the default branch must be pinned to when only the policy authorizes
/// it. `None` when a human approved, or when the pull request targets another branch.
pub fn policy_merge_pin(state: &FlowState) -> Option<String> {
    (merge_targets_default_branch(state) && !holds_human_approval(state))
        .then(|| policy_approved_sha(state))
        .flatten()
}

/// True when `gh.merge` may run: a human approved it, the approvals policy allowed it, or the
/// pull request targets a branch other than the default one.
pub fn merge_is_authorized(state: &FlowState) -> bool {
    !merge_targets_default_branch(state)
        || holds_human_approval(state)
        || policy_approved_sha(state).is_some()
}
