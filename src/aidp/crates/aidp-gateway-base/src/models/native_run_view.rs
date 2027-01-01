use crate::models::native_run_start::StartNativeRun;
use crate::models::native_stage_view::NativeStageView;
use aidp_core::models::assumption::Assumption;
use aidp_core::models::enums::run_status::RunStatus;
use aidp_core::models::escalation::Escalation;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A native run as the API shows it and as the daemon persists it in the `runs.native` column.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(rename = "RunDetail"))]
#[serde(rename_all = "camelCase")]
pub struct NativeRunView {
    pub run_id: String,
    pub template_id: String,
    pub status: RunStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub reason: Option<String>,
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub workspace: PathBuf,
    #[cfg_attr(feature = "ts", ts(type = "string"))]
    pub run_dir: PathBuf,
    /// The launch request, kept so a restart relaunches with the same settings; empty once the run's detail is purged.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(skip))]
    pub request: StartNativeRun,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub pending_gate: Option<String>,
    pub started_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub ended_at: Option<String>,
    /// Stage names grouped in dependency layers, as the stored run state records them.
    #[serde(default)]
    pub plan: Vec<Vec<String>>,
    pub stages: Vec<NativeStageView>,
    /// True when the run never asks: stages journal assumptions instead.
    #[serde(default)]
    pub autonomous: bool,
    /// Choices autonomous stages took in place of a question.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<_>"))]
    pub assumptions: Vec<Assumption>,
    /// Decisions stages escalated to a human.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<_>"))]
    pub escalations: Vec<Escalation>,
    /// True once the detail of the final run was purged: only its summary, stages and costs remain.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(feature = "ts", ts(optional, as = "Option<_>"))]
    pub detail_purged: bool,
}

impl NativeRunView {
    /// What the run works on: its ticket, else its target.
    pub fn subject(&self) -> Option<&str> {
        self.request
            .ticket
            .as_deref()
            .or(self.request.target.as_deref())
    }

    /// The row named `name`.
    pub fn stage(&self, name: &str) -> Option<&NativeStageView> {
        self.stages.iter().find(|row| row.name == name)
    }

    /// The position of the row named `name`, appended as pending when absent (plan tasks and shards).
    pub fn stage_position_or_insert(&mut self, name: &str) -> usize {
        if let Some(position) = self.stages.iter().position(|row| row.name == name) {
            return position;
        }
        self.stages.push(NativeStageView::pending(name));
        self.stages.len() - 1
    }

    /// The row named `name`, appended as pending when absent.
    pub fn stage_or_insert(&mut self, name: &str) -> &mut NativeStageView {
        let position = self.stage_position_or_insert(name);
        &mut self.stages[position]
    }

    /// Every session id of the run, in launch order.
    pub fn session_ids(&self) -> Vec<String> {
        self.stages
            .iter()
            .flat_map(|row| row.session_ids.iter().cloned())
            .collect()
    }
}
