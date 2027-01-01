use crate::health::WorktreeRemoveFailure;
use crate::models::hooks_status::HooksStatus;
use crate::models::login_report::LoginReport;
use crate::models::provider_health::ProviderHealth;
use crate::models::providers_config_status::ProvidersConfigStatus;
use crate::models::session_counts::SessionCounts;
use crate::models::state_dir_info::StateDirInfo;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

/// The body of `GET /api/diagnostics`, before the daemon adds its own blocks.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthReport<'a> {
    pub ok: bool,
    pub providers_config: ProvidersConfigStatus,
    pub doctor: Value,
    pub hooks: HooksStatus,
    pub claude_login: &'a LoginReport,
    /// The same login, keyed by the default provider; empty without one.
    pub provider_login: BTreeMap<String, &'a LoginReport>,
    pub state_dir: StateDirInfo,
    pub sessions: SessionCounts,
    pub aidp_binary: Value,
    pub providers: Vec<ProviderHealth>,
    pub worktrees_remove_failed: Vec<WorktreeRemoveFailure>,
    pub threads: Value,
}
