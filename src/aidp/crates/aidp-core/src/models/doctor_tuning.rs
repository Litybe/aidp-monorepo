use crate::models::constants::settings_doctor::{
    DEFAULT_INVESTIGATION_RETRY_DELAY_MS, DEFAULT_MAX_INVESTIGATION_FAILURES,
    DEFAULT_MAX_TRANSIENT_RETRIES, DEFAULT_MAX_TRANSIENT_RETRIES_PER_TICKET,
    DEFAULT_MIN_CONFIDENCE, DEFAULT_RETRY_BACKOFF_BASE_MS, DEFAULT_TICK_SECONDS,
    DEFAULT_UNITY_HEARTBEAT_STALE_SECONDS, DEFAULT_WAITING_EXTERNAL_MINUTES,
};
use crate::settings::{
    ratio, seconds, BOUND_COUNT, BOUND_COUNT_OR_ZERO, BOUND_MILLIS, BOUND_MINUTES, BOUND_SECONDS,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// `doctor_tuning:` section: retry, backoff and confidence thresholds of the pipeline doctor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DoctorTuning {
    pub max_transient_retries: usize,
    pub max_transient_retries_per_ticket: usize,
    pub retry_backoff_base_ms: i64,
    pub investigation_retry_delay_ms: i64,
    pub max_investigation_failures: u32,
    pub tick_seconds: u64,
    pub waiting_external_minutes: i64,
    pub min_confidence: f64,
    pub unity_heartbeat_stale_seconds: i64,
}

impl DoctorTuning {
    pub fn max_transient_retries(&self) -> usize {
        BOUND_COUNT_OR_ZERO.clamp_usize(self.max_transient_retries)
    }

    pub fn max_transient_retries_per_ticket(&self) -> usize {
        BOUND_COUNT_OR_ZERO.clamp_usize(self.max_transient_retries_per_ticket)
    }

    pub fn retry_backoff_base_ms(&self) -> i64 {
        BOUND_MILLIS.clamp_i64(self.retry_backoff_base_ms)
    }

    pub fn investigation_retry_delay_ms(&self) -> i64 {
        BOUND_MILLIS.clamp_i64(self.investigation_retry_delay_ms)
    }

    pub fn max_investigation_failures(&self) -> u32 {
        BOUND_COUNT.clamp_u32(self.max_investigation_failures)
    }

    pub fn tick_interval(&self) -> Duration {
        seconds(BOUND_SECONDS, self.tick_seconds)
    }

    pub fn waiting_external_minutes(&self) -> i64 {
        BOUND_MINUTES.clamp_i64(self.waiting_external_minutes)
    }

    pub fn min_confidence(&self) -> f64 {
        ratio(self.min_confidence)
    }

    pub fn unity_heartbeat_stale_seconds(&self) -> i64 {
        BOUND_SECONDS.clamp_i64(self.unity_heartbeat_stale_seconds)
    }
}

impl Default for DoctorTuning {
    fn default() -> Self {
        DoctorTuning {
            max_transient_retries: DEFAULT_MAX_TRANSIENT_RETRIES,
            max_transient_retries_per_ticket: DEFAULT_MAX_TRANSIENT_RETRIES_PER_TICKET,
            retry_backoff_base_ms: DEFAULT_RETRY_BACKOFF_BASE_MS,
            investigation_retry_delay_ms: DEFAULT_INVESTIGATION_RETRY_DELAY_MS,
            max_investigation_failures: DEFAULT_MAX_INVESTIGATION_FAILURES,
            tick_seconds: DEFAULT_TICK_SECONDS,
            waiting_external_minutes: DEFAULT_WAITING_EXTERNAL_MINUTES,
            min_confidence: DEFAULT_MIN_CONFIDENCE,
            unity_heartbeat_stale_seconds: DEFAULT_UNITY_HEARTBEAT_STALE_SECONDS,
        }
    }
}
