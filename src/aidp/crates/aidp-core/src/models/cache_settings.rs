use crate::models::constants::settings_caches::{
    DEFAULT_CATALOG_TTL_SECONDS, DEFAULT_MEMORY_TTL_SECONDS, DEFAULT_MERGE_PROBE_INTERVAL_MS,
    DEFAULT_PR_RULES_TTL_MS, DEFAULT_PR_STATUS_TTL_MS, DEFAULT_SQUAD_TTL_MS,
    DEFAULT_SWR_MAX_ENTRIES, DEFAULT_TEMPLATE_CATALOG_REFRESH_MS, DEFAULT_TICKET_PR_TTL_SECONDS,
    DEFAULT_WORKTREES_TTL_SECONDS,
};
use crate::settings::{seconds, BOUND_COUNT, BOUND_MILLIS, BOUND_SECONDS};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// `caches:` section: lifetimes and sizes of the gateway's caches and refresh intervals.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CacheSettings {
    pub pr_status_ttl_ms: i64,
    pub pr_rules_ttl_ms: i64,
    pub squad_ttl_ms: i64,
    pub worktrees_ttl_seconds: u64,
    pub ticket_pr_ttl_seconds: u64,
    pub catalog_ttl_seconds: u64,
    pub memory_ttl_seconds: u64,
    pub swr_max_entries: usize,
    pub template_catalog_refresh_ms: i64,
    pub merge_probe_interval_ms: i64,
}

impl CacheSettings {
    pub fn pr_status_ttl_ms(&self) -> i64 {
        BOUND_MILLIS.clamp_i64(self.pr_status_ttl_ms)
    }

    pub fn pr_rules_ttl_ms(&self) -> i64 {
        BOUND_MILLIS.clamp_i64(self.pr_rules_ttl_ms)
    }

    pub fn squad_ttl_ms(&self) -> i64 {
        BOUND_MILLIS.clamp_i64(self.squad_ttl_ms)
    }

    pub fn worktrees_ttl(&self) -> Duration {
        seconds(BOUND_SECONDS, self.worktrees_ttl_seconds)
    }

    pub fn ticket_pr_ttl(&self) -> Duration {
        seconds(BOUND_SECONDS, self.ticket_pr_ttl_seconds)
    }

    pub fn catalog_ttl(&self) -> Duration {
        seconds(BOUND_SECONDS, self.catalog_ttl_seconds)
    }

    pub fn memory_ttl(&self) -> Duration {
        seconds(BOUND_SECONDS, self.memory_ttl_seconds)
    }

    pub fn swr_max_entries(&self) -> usize {
        BOUND_COUNT.clamp_usize(self.swr_max_entries)
    }

    pub fn template_catalog_refresh_ms(&self) -> i64 {
        BOUND_MILLIS.clamp_i64(self.template_catalog_refresh_ms)
    }

    pub fn merge_probe_interval_ms(&self) -> i64 {
        BOUND_MILLIS.clamp_i64(self.merge_probe_interval_ms)
    }
}

impl Default for CacheSettings {
    fn default() -> Self {
        CacheSettings {
            pr_status_ttl_ms: DEFAULT_PR_STATUS_TTL_MS,
            pr_rules_ttl_ms: DEFAULT_PR_RULES_TTL_MS,
            squad_ttl_ms: DEFAULT_SQUAD_TTL_MS,
            worktrees_ttl_seconds: DEFAULT_WORKTREES_TTL_SECONDS,
            ticket_pr_ttl_seconds: DEFAULT_TICKET_PR_TTL_SECONDS,
            catalog_ttl_seconds: DEFAULT_CATALOG_TTL_SECONDS,
            memory_ttl_seconds: DEFAULT_MEMORY_TTL_SECONDS,
            swr_max_entries: DEFAULT_SWR_MAX_ENTRIES,
            template_catalog_refresh_ms: DEFAULT_TEMPLATE_CATALOG_REFRESH_MS,
            merge_probe_interval_ms: DEFAULT_MERGE_PROBE_INTERVAL_MS,
        }
    }
}
