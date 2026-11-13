//! The human approval a merge needs: a `human` step of the run answered `approve`.

use crate::model::{FlowDef, FlowState, Step, StepKind, StepStatus};
use crate::models::constants::merge::OUTPUT_DECISION;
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
