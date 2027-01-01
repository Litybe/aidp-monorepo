//! Run state: init, load, persist, render.

mod cold;
mod cost;
mod db;
mod fold;
mod gates;
mod import;
mod init;
pub mod layout;
mod purge;
mod reconcile;
mod render;
pub mod row;
mod stage_knowledge;
pub mod system_ports;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

use crate::pipeline::Placement;
use std::path::{Path, PathBuf};

#[cfg(test)]
use std::collections::BTreeMap;

pub use crate::models::run_state::{
    GateDecision, LoopState, RunCost, RunPorts, RunState, StageState, StageStatus, StageUsage,
};

pub use crate::feature_key::feature_key;
pub use crate::models::constants::run_inputs::{INPUT_JIRA_KEY, INPUT_TARGET};
pub use crate::models::enums::complexity_bucket::ComplexityBucket;
pub use crate::models::enums::envelope_status::EnvelopeStatus;
pub use crate::models::enums::gate_decision_kind::GateDecisionKind;
pub use crate::models::enums::run_status::RunStatus;
pub use crate::models::enums::usage_source::UsageSource;
pub use crate::models::enums::workflow_status::WorkflowStatus;
pub use db::{
    count, create, create_in, database_for, find, find_by_client_request_id, find_by_dir,
    find_by_workflow_run_id, find_summary, list, list_ended_since, list_summaries, list_unsettled,
    load_from, load_in, pixellab_missing, record_pixellab, repos, revision, revision_by_dir,
    run_dir_for_in, save, save_in, update, update_native, update_native_journaled, update_state,
    update_with, workspaces_of_repo, write_run, write_run_at,
};
pub use fold::{fold_workflow_result, plan_accounting_anomalies};
pub use gates::{
    anchor_not_persisted, apply_resume, approved_gates, mark_stage_complete, mark_stage_skipped,
    overall_status, parse_auto_approve_gates, parse_resume_anchor, read_resume_anchor,
    record_abort, record_resume, record_resume_with, resolve_approve_gates, stage_complete_noop,
    stage_skip, ResumeAnchor, WORKFLOW_RESULT_FILE,
};
pub use import::{import_report, import_tree};
pub use init::{ensure_knowledge_snapshot, init, init_with, init_with_mode, new_run_id};
pub use purge::{purge_details, purge_legacy_documents};
pub use reconcile::{
    carry_over_task_outcomes, merge_plan_schedules, reconcile, reconcile_reading, reconcile_with,
    record_plan_schedules,
};
pub use render::{render_progress, render_summary};
pub use stage_knowledge::{ensure_stage_knowledge, fill_stage_knowledge, stage_context_request};

impl RunState {
    /// The shared per-feature directory (`…/<feature>/`, in the vault under `Pipelines/<repo>/` or
    /// in the legacy `.aidp/pipelines/`).
    pub fn ticket_root(&self) -> PathBuf {
        self.run_dir
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.run_dir.clone())
    }

    /// Directory holding `stage_name`'s artifacts, per its [`Placement`]: knowledge stages resolve
    /// to the per-project knowledge dir, research stages to the shared ticket root.
    pub fn stage_dir(&self, stage_name: &str, placement: Placement) -> PathBuf {
        stage_dir_of(
            stage_name,
            placement,
            &self.knowledge_dir(),
            &self.ticket_root(),
            &self.run_dir,
        )
    }

    /// The per-project knowledge directory.
    pub fn knowledge_dir(&self) -> PathBuf {
        self.knowledge_root
            .clone()
            .unwrap_or_else(|| self.ticket_root())
    }

    /// The per-feature layer of the knowledge base — `<knowledge_dir>/Features`.
    pub fn knowledge_features_dir(&self) -> PathBuf {
        crate::knowledge::features_dir(&self.knowledge_dir())
    }
}

/// The one placement rule of a stage's artifacts, for a run being built or already stored.
fn stage_dir_of(
    stage_name: &str,
    placement: Placement,
    knowledge_dir: &Path,
    ticket_root: &Path,
    run_dir: &Path,
) -> PathBuf {
    match placement {
        Placement::Knowledge => knowledge_dir.to_path_buf(),
        Placement::KnowledgeFeature => crate::knowledge::features_dir(knowledge_dir),
        Placement::Ticket => ticket_root.join(stage_segment(stage_name)),
        Placement::Run => run_dir.join(stage_segment(stage_name)),
    }
}

/// Fallback segment for a stage name that cannot be sanitized. Never
/// `_`-prefixed: that prefix is reserved for generated index notes.
const INVALID_STAGE_SEGMENT: &str = "invalid-stage";
const MAX_STAGE_NAME_LENGTH: usize = 64;

/// The stage-name rule, which every declared stage name, `<composite>__<stage>` included, satisfies.
fn is_safe_stage_name(name: &str) -> bool {
    aidp_util::identifier::is_safe_identifier(name, MAX_STAGE_NAME_LENGTH)
}

/// One safe path segment for `stage_name`, disambiguated when the name is invalid.
fn stage_segment(stage_name: &str) -> String {
    if is_safe_stage_name(stage_name) {
        return stage_name.to_string();
    }
    match crate::vault::sanitize_segment(stage_name) {
        Some(s) if !s.starts_with('_') && is_safe_segment(&s) => s,
        _ => format!("{INVALID_STAGE_SEGMENT}-{}", short_hash(stage_name)),
    }
}

/// Short, stable, filesystem-safe hash of an arbitrary raw stage name, used
/// only to disambiguate the [`INVALID_STAGE_SEGMENT`] fallback.
fn short_hash(s: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    s.hash(&mut hasher);
    format!("{:08x}", (hasher.finish() & 0xffff_ffff) as u32)
}

/// Defense in depth on whatever `sanitize_segment` returned.
fn is_safe_segment(s: &str) -> bool {
    !s.is_empty() && s != "." && !s.contains("..") && !s.contains(['/', '\\', ':'])
}

#[cfg(test)]
#[path = "../../tests/unit/run_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../../tests/unit/run_status_tests.rs"]
mod run_status_tests;
