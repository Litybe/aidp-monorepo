//! Process-wide user settings: the defaults until a loaded `config.yaml` installs its own.

use crate::models::agents_settings::AgentsSettings;
use crate::models::cache_settings::CacheSettings;
use crate::models::constants::settings_limits::{
    MAX_COUNT, MAX_DAYS, MAX_HOOK_DEADLINE_SECONDS, MAX_MILLIS, MAX_MINUTES, MAX_RATIO,
    MAX_SECONDS, MAX_SIZE, MAX_WEIGHT, MIN_BUSY_MILLIS, MIN_CACHE_BYTES, MIN_CHARS,
    MIN_CONNECT_SECONDS, MIN_FILE_BYTES, MIN_LONG_READ_SECONDS, MIN_TIMEOUT_SECONDS, MIN_WEIGHT,
    MIN_ZERO, SECONDS_PER_MINUTE,
};
use crate::models::constants::settings_network::SETTINGS_MIN_VALUE;
use crate::models::doctor_tuning::DoctorTuning;
use crate::models::gateway_config::GatewayConfig;
use crate::models::memory_settings::MemorySettings;
use crate::models::network_settings::NetworkSettings;
use crate::models::programs_settings::ProgramsSettings;
use crate::models::system_settings::SystemSettings;
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

static CURRENT: LazyLock<RwLock<Arc<SystemSettings>>> =
    LazyLock::new(|| RwLock::new(Arc::new(SystemSettings::default())));

/// The settings in force.
pub fn current() -> Arc<SystemSettings> {
    let guard = CURRENT
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    Arc::clone(&guard)
}

/// Makes `settings` the ones in force; nothing changes when they already are.
pub fn install(settings: SystemSettings) {
    let unchanged = *current() == settings;
    if unchanged {
        return;
    }
    let mut guard = CURRENT
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if **guard != settings {
        *guard = Arc::new(settings);
    }
}

/// Inclusive range of a whole-number setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Whole {
    pub min: u64,
    pub max: u64,
}

impl Whole {
    pub fn clamp(self, value: u64) -> u64 {
        value.clamp(self.min, self.max)
    }

    pub fn clamp_i64(self, value: i64) -> i64 {
        u64::try_from(value).map_or(self.min, |v| self.clamp(v)) as i64
    }

    pub fn clamp_usize(self, value: usize) -> usize {
        usize::try_from(self.clamp(value as u64)).unwrap_or(usize::MAX)
    }

    pub fn clamp_u32(self, value: u32) -> u32 {
        u32::try_from(self.clamp(u64::from(value))).unwrap_or(u32::MAX)
    }
}

/// Range of a setting as the settings API reports it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    Whole(Whole),
    Real { min: f64, max: f64 },
}

/// One numeric setting and its range.
#[derive(Debug, Clone, Copy)]
pub struct SettingLimit {
    pub path: &'static [&'static str],
    pub limit: Limit,
}

pub const BOUND_SECONDS: Whole = Whole {
    min: SETTINGS_MIN_VALUE,
    max: MAX_SECONDS,
};
pub const BOUND_HOOK_SECONDS: Whole = Whole {
    min: SETTINGS_MIN_VALUE,
    max: MAX_HOOK_DEADLINE_SECONDS,
};
pub const BOUND_MILLIS: Whole = Whole {
    min: SETTINGS_MIN_VALUE,
    max: MAX_MILLIS,
};
pub const BOUND_MINUTES: Whole = Whole {
    min: SETTINGS_MIN_VALUE,
    max: MAX_MINUTES,
};
/// Idle minutes before a cache is dropped; `0` keeps it.
pub const BOUND_KEEP_MINUTES: Whole = Whole {
    min: MIN_ZERO,
    max: MAX_MINUTES,
};
pub const BOUND_DAYS: Whole = Whole {
    min: SETTINGS_MIN_VALUE,
    max: MAX_DAYS,
};
pub const BOUND_DAYS_OR_ZERO: Whole = Whole {
    min: MIN_ZERO,
    max: MAX_DAYS,
};
pub const BOUND_COUNT: Whole = Whole {
    min: SETTINGS_MIN_VALUE,
    max: MAX_COUNT,
};
pub const BOUND_COUNT_OR_ZERO: Whole = Whole {
    min: MIN_ZERO,
    max: MAX_COUNT,
};
pub const BOUND_CONNECT_SECONDS: Whole = Whole {
    min: MIN_CONNECT_SECONDS,
    max: MAX_SECONDS,
};
pub const BOUND_TIMEOUT_SECONDS: Whole = Whole {
    min: MIN_TIMEOUT_SECONDS,
    max: MAX_SECONDS,
};
pub const BOUND_LONG_READ_SECONDS: Whole = Whole {
    min: MIN_LONG_READ_SECONDS,
    max: MAX_SECONDS,
};
pub const BOUND_FILE_BYTES: Whole = Whole {
    min: MIN_FILE_BYTES,
    max: MAX_SIZE,
};
pub const BOUND_CHARS: Whole = Whole {
    min: MIN_CHARS,
    max: MAX_SIZE,
};
pub const BOUND_BUSY_MILLIS: Whole = Whole {
    min: MIN_BUSY_MILLIS,
    max: MAX_MILLIS,
};
pub const BOUND_CACHE_BYTES: Whole = Whole {
    min: MIN_CACHE_BYTES,
    max: MAX_SIZE,
};
pub const BOUND_SIZE_OR_ZERO: Whole = Whole {
    min: MIN_ZERO,
    max: MAX_SIZE,
};

const fn whole(path: &'static [&'static str], bound: Whole) -> SettingLimit {
    SettingLimit {
        path,
        limit: Limit::Whole(bound),
    }
}

const fn ratio_limit(path: &'static [&'static str]) -> SettingLimit {
    SettingLimit {
        path,
        limit: Limit::Real {
            min: MIN_WEIGHT,
            max: MAX_RATIO,
        },
    }
}

const fn weight_limit(path: &'static [&'static str]) -> SettingLimit {
    SettingLimit {
        path,
        limit: Limit::Real {
            min: MIN_WEIGHT,
            max: MAX_WEIGHT,
        },
    }
}

/// Every numeric setting with its range: the one table the accessors, the API validation and the API reply share.
pub const LIMITS: &[SettingLimit] = &[
    whole(
        &["network", "connect_timeout_seconds"],
        BOUND_CONNECT_SECONDS,
    ),
    whole(&["network", "read_timeout_seconds"], BOUND_TIMEOUT_SECONDS),
    whole(&["network", "write_timeout_seconds"], BOUND_TIMEOUT_SECONDS),
    whole(
        &["network", "long_read_timeout_seconds"],
        BOUND_LONG_READ_SECONDS,
    ),
    whole(&["gateway", "max_live_sessions"], BOUND_COUNT),
    whole(&["gateway", "read_only_sessions"], BOUND_COUNT),
    whole(&["gateway", "max_open_streams"], BOUND_COUNT),
    whole(&["gateway", "agent_job_timeout_minutes"], BOUND_MINUTES),
    whole(
        &["gateway", "action_timeout_seconds"],
        BOUND_TIMEOUT_SECONDS,
    ),
    whole(
        &["gateway", "git_push_timeout_seconds"],
        BOUND_TIMEOUT_SECONDS,
    ),
    whole(
        &["gateway", "unity_refresh_timeout_seconds"],
        BOUND_TIMEOUT_SECONDS,
    ),
    whole(&["gateway", "detail_retention_days"], BOUND_DAYS_OR_ZERO),
    whole(
        &["agents", "distill_timeout_seconds"],
        BOUND_TIMEOUT_SECONDS,
    ),
    whole(&["agents", "hook_deadline_seconds"], BOUND_HOOK_SECONDS),
    whole(
        &["doctor_tuning", "max_transient_retries"],
        BOUND_COUNT_OR_ZERO,
    ),
    whole(
        &["doctor_tuning", "max_transient_retries_per_ticket"],
        BOUND_COUNT_OR_ZERO,
    ),
    whole(&["doctor_tuning", "retry_backoff_base_ms"], BOUND_MILLIS),
    whole(
        &["doctor_tuning", "investigation_retry_delay_ms"],
        BOUND_MILLIS,
    ),
    whole(
        &["doctor_tuning", "max_investigation_failures"],
        BOUND_COUNT,
    ),
    whole(&["doctor_tuning", "tick_seconds"], BOUND_SECONDS),
    whole(
        &["doctor_tuning", "waiting_external_minutes"],
        BOUND_MINUTES,
    ),
    ratio_limit(&["doctor_tuning", "min_confidence"]),
    whole(
        &["doctor_tuning", "unity_heartbeat_stale_seconds"],
        BOUND_SECONDS,
    ),
    whole(&["memory", "markdown_max_chars"], BOUND_CHARS),
    whole(&["memory", "markdown_overlap_chars"], BOUND_SIZE_OR_ZERO),
    whole(&["memory", "code_max_chars"], BOUND_CHARS),
    whole(&["memory", "max_file_bytes"], BOUND_FILE_BYTES),
    whole(&["memory", "stale_after_days"], BOUND_DAYS),
    ratio_limit(&["memory", "mmr_lambda"]),
    ratio_limit(&["memory", "dedup_similarity"]),
    whole(&["memory", "busy_timeout_ms"], BOUND_BUSY_MILLIS),
    whole(&["memory", "vector_cache_max_bytes"], BOUND_CACHE_BYTES),
    whole(&["memory", "vector_cache_max_matrices"], BOUND_COUNT),
    whole(&["memory", "vector_cache_idle_minutes"], BOUND_KEEP_MINUTES),
    whole(&["memory", "hook_max_chars"], BOUND_CHARS),
    whole(&["memory", "hook_k"], BOUND_COUNT),
    weight_limit(&["memory", "source_weights", "memory"]),
    weight_limit(&["memory", "source_weights", "bible"]),
    weight_limit(&["memory", "source_weights", "doc"]),
    weight_limit(&["memory", "source_weights", "code"]),
    weight_limit(&["memory", "source_weights", "knowledge"]),
    weight_limit(&["memory", "source_weights", "ticket"]),
    whole(&["caches", "pr_status_ttl_ms"], BOUND_MILLIS),
    whole(&["caches", "pr_rules_ttl_ms"], BOUND_MILLIS),
    whole(&["caches", "squad_ttl_ms"], BOUND_MILLIS),
    whole(&["caches", "worktrees_ttl_seconds"], BOUND_SECONDS),
    whole(&["caches", "ticket_pr_ttl_seconds"], BOUND_SECONDS),
    whole(&["caches", "catalog_ttl_seconds"], BOUND_SECONDS),
    whole(&["caches", "memory_ttl_seconds"], BOUND_SECONDS),
    whole(&["caches", "swr_max_entries"], BOUND_COUNT),
    whole(&["caches", "template_catalog_refresh_ms"], BOUND_MILLIS),
    whole(&["caches", "merge_probe_interval_ms"], BOUND_MILLIS),
];

impl SystemSettings {
    /// A copy with every field replaced by its accessor's value: what is in force once clamped.
    pub fn effective(&self) -> SystemSettings {
        let memory = &self.memory;
        SystemSettings {
            programs: ProgramsSettings {
                git: self.programs.git().to_string(),
                gh: self.programs.gh().to_string(),
                powershell: self.programs.powershell().to_string(),
            },
            network: NetworkSettings {
                connect_timeout_seconds: self.network.connect_timeout().as_secs(),
                read_timeout_seconds: self.network.read_timeout().as_secs(),
                write_timeout_seconds: self.network.write_timeout().as_secs(),
                long_read_timeout_seconds: self.network.long_read_timeout().as_secs(),
            },
            gateway: GatewayConfig {
                max_live_sessions: self.gateway.max_live_sessions(),
                read_only_sessions: self.gateway.read_only_sessions(),
                max_open_streams: self.gateway.max_open_streams(),
                agent_job_timeout_minutes: self.gateway.agent_job_timeout_minutes(),
                action_timeout_seconds: self.gateway.action_timeout().as_secs(),
                git_push_timeout_seconds: self.gateway.git_push_timeout().as_secs(),
                unity_refresh_timeout_seconds: self.gateway.unity_refresh_timeout().as_secs(),
                detail_retention_days: self.gateway.detail_retention_days(),
            },
            agents: AgentsSettings {
                pr_fix_model: self.agents.pr_fix_model().to_string(),
                distill_model: self.agents.distill_model().to_string(),
                distill_timeout_seconds: self.agents.distill_timeout().as_secs(),
                hook_deadline_seconds: self.agents.hook_deadline().as_secs(),
                embedding_model: self.agents.embedding_model().to_string(),
            },
            doctor_tuning: DoctorTuning {
                max_transient_retries: self.doctor_tuning.max_transient_retries(),
                max_transient_retries_per_ticket: self
                    .doctor_tuning
                    .max_transient_retries_per_ticket(),
                retry_backoff_base_ms: self.doctor_tuning.retry_backoff_base_ms(),
                investigation_retry_delay_ms: self.doctor_tuning.investigation_retry_delay_ms(),
                max_investigation_failures: self.doctor_tuning.max_investigation_failures(),
                tick_seconds: self.doctor_tuning.tick_interval().as_secs(),
                waiting_external_minutes: self.doctor_tuning.waiting_external_minutes(),
                min_confidence: self.doctor_tuning.min_confidence(),
                unity_heartbeat_stale_seconds: self.doctor_tuning.unity_heartbeat_stale_seconds(),
            },
            memory: MemorySettings {
                markdown_max_chars: memory.markdown_max_chars(),
                markdown_overlap_chars: memory.markdown_overlap_chars(),
                code_max_chars: memory.code_max_chars(),
                max_file_bytes: memory.max_file_bytes(),
                stale_after_days: memory.stale_after_days(),
                mmr_lambda: memory.mmr_lambda(),
                dedup_similarity: memory.dedup_similarity(),
                busy_timeout_ms: u64::try_from(memory.busy_timeout().as_millis())
                    .unwrap_or(u64::MAX),
                vector_cache_max_bytes: memory.vector_cache_max_bytes(),
                vector_cache_max_matrices: memory.vector_cache_max_matrices(),
                vector_cache_idle_minutes: memory.vector_cache_idle().as_secs()
                    / SECONDS_PER_MINUTE,
                hook_max_chars: memory.hook_max_chars(),
                hook_k: memory.hook_k(),
                source_weights: memory.source_weights(),
            },
            caches: CacheSettings {
                pr_status_ttl_ms: self.caches.pr_status_ttl_ms(),
                pr_rules_ttl_ms: self.caches.pr_rules_ttl_ms(),
                squad_ttl_ms: self.caches.squad_ttl_ms(),
                worktrees_ttl_seconds: self.caches.worktrees_ttl().as_secs(),
                ticket_pr_ttl_seconds: self.caches.ticket_pr_ttl().as_secs(),
                catalog_ttl_seconds: self.caches.catalog_ttl().as_secs(),
                memory_ttl_seconds: self.caches.memory_ttl().as_secs(),
                swr_max_entries: self.caches.swr_max_entries(),
                template_catalog_refresh_ms: self.caches.template_catalog_refresh_ms(),
                merge_probe_interval_ms: self.caches.merge_probe_interval_ms(),
            },
        }
    }
}

pub(crate) fn seconds(bound: Whole, value: u64) -> Duration {
    Duration::from_secs(bound.clamp(value))
}

pub(crate) fn weight(value: f64) -> f64 {
    if value.is_nan() {
        MIN_WEIGHT
    } else {
        value.clamp(MIN_WEIGHT, MAX_WEIGHT)
    }
}

pub(crate) fn ratio(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

pub(crate) fn trimmed_or<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback
    } else {
        trimmed
    }
}

#[cfg(test)]
#[path = "../tests/unit/settings_tests.rs"]
mod tests;
