//! Process-wide user settings: the defaults until a loaded `config.yaml` installs its own.

use crate::models::constants::settings_limits::{
    MAX_COUNT, MAX_DAYS, MAX_HOOK_DEADLINE_SECONDS, MAX_MILLIS, MAX_MINUTES, MAX_RATIO,
    MAX_SECONDS, MAX_SIZE, MAX_WEIGHT, MIN_WEIGHT, MIN_ZERO,
};
use crate::models::constants::settings_network::SETTINGS_MIN_VALUE;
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
pub const BOUND_DAYS: Whole = Whole {
    min: SETTINGS_MIN_VALUE,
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
pub const BOUND_SIZE: Whole = Whole {
    min: SETTINGS_MIN_VALUE,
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
    whole(&["network", "connect_timeout_seconds"], BOUND_SECONDS),
    whole(&["network", "read_timeout_seconds"], BOUND_SECONDS),
    whole(&["network", "write_timeout_seconds"], BOUND_SECONDS),
    whole(&["network", "long_read_timeout_seconds"], BOUND_SECONDS),
    whole(&["gateway", "max_live_sessions"], BOUND_COUNT),
    whole(&["gateway", "read_only_sessions"], BOUND_COUNT),
    whole(&["gateway", "max_open_streams"], BOUND_COUNT),
    whole(&["gateway", "agent_job_timeout_minutes"], BOUND_MINUTES),
    whole(&["gateway", "action_timeout_seconds"], BOUND_SECONDS),
    whole(&["gateway", "git_push_timeout_seconds"], BOUND_SECONDS),
    whole(&["gateway", "unity_refresh_timeout_seconds"], BOUND_SECONDS),
    whole(&["agents", "distill_timeout_seconds"], BOUND_SECONDS),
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
    whole(&["memory", "markdown_max_chars"], BOUND_SIZE),
    whole(&["memory", "markdown_overlap_chars"], BOUND_SIZE_OR_ZERO),
    whole(&["memory", "code_max_chars"], BOUND_SIZE),
    whole(&["memory", "max_file_bytes"], BOUND_SIZE),
    whole(&["memory", "stale_after_days"], BOUND_DAYS),
    ratio_limit(&["memory", "mmr_lambda"]),
    ratio_limit(&["memory", "dedup_similarity"]),
    whole(&["memory", "busy_timeout_ms"], BOUND_MILLIS),
    whole(&["memory", "vector_cache_max_bytes"], BOUND_SIZE),
    whole(&["memory", "vector_cache_max_matrices"], BOUND_COUNT),
    whole(&["memory", "vector_cache_idle_minutes"], BOUND_MINUTES),
    whole(&["memory", "hook_max_chars"], BOUND_SIZE),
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

pub(crate) fn seconds(value: u64) -> Duration {
    Duration::from_secs(BOUND_SECONDS.clamp(value))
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
