use crate::models::constants::gateway::{
    DEFAULT_ACTION_TIMEOUT_SECONDS, DEFAULT_AGENT_JOB_TIMEOUT_MINUTES,
    DEFAULT_DETAIL_RETENTION_DAYS, DEFAULT_GIT_PUSH_TIMEOUT_SECONDS, DEFAULT_MAX_LIVE_SESSIONS,
    DEFAULT_MAX_OPEN_STREAMS, DEFAULT_READ_ONLY_SESSIONS, DEFAULT_UNITY_REFRESH_TIMEOUT_SECONDS,
};
use crate::settings::{
    seconds, BOUND_COUNT, BOUND_DAYS_OR_ZERO, BOUND_MINUTES, BOUND_TIMEOUT_SECONDS,
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Gateway tunables; every accessor clamps into its range so a `0` cannot stall the daemon and a huge value cannot overflow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GatewayConfig {
    /// Sessions live at once, across every project; more are queued.
    #[serde(default = "GatewayConfig::default_max_live_sessions")]
    pub max_live_sessions: usize,
    /// Read-only (plan mode) sessions live at once per workspace.
    #[serde(default = "GatewayConfig::default_read_only_sessions")]
    pub read_only_sessions: usize,
    /// SSE streams open at once.
    #[serde(default = "GatewayConfig::default_max_open_streams")]
    pub max_open_streams: usize,
    /// Minutes a native agent job may run.
    #[serde(default = "GatewayConfig::default_agent_job_timeout_minutes")]
    pub agent_job_timeout_minutes: u32,
    /// Seconds a flow action may run unless its own timeout applies.
    #[serde(default = "GatewayConfig::default_action_timeout_seconds")]
    pub action_timeout_seconds: u64,
    /// Seconds a `git push` flow action may run.
    #[serde(default = "GatewayConfig::default_git_push_timeout_seconds")]
    pub git_push_timeout_seconds: u64,
    /// Seconds a Unity refresh flow action may run.
    #[serde(default = "GatewayConfig::default_unity_refresh_timeout_seconds")]
    pub unity_refresh_timeout_seconds: u64,
    /// Days a final session, flow, run, legacy import or archived ticket keeps its detail; `0` never purges. Read at each purge pass.
    #[serde(default = "GatewayConfig::default_detail_retention_days")]
    pub detail_retention_days: u32,
}

impl GatewayConfig {
    fn default_max_live_sessions() -> usize {
        DEFAULT_MAX_LIVE_SESSIONS
    }
    fn default_read_only_sessions() -> usize {
        DEFAULT_READ_ONLY_SESSIONS
    }
    fn default_max_open_streams() -> usize {
        DEFAULT_MAX_OPEN_STREAMS
    }
    fn default_agent_job_timeout_minutes() -> u32 {
        DEFAULT_AGENT_JOB_TIMEOUT_MINUTES
    }

    fn default_action_timeout_seconds() -> u64 {
        DEFAULT_ACTION_TIMEOUT_SECONDS
    }
    fn default_git_push_timeout_seconds() -> u64 {
        DEFAULT_GIT_PUSH_TIMEOUT_SECONDS
    }
    fn default_unity_refresh_timeout_seconds() -> u64 {
        DEFAULT_UNITY_REFRESH_TIMEOUT_SECONDS
    }

    fn default_detail_retention_days() -> u32 {
        DEFAULT_DETAIL_RETENTION_DAYS
    }

    pub fn max_live_sessions(&self) -> usize {
        BOUND_COUNT.clamp_usize(self.max_live_sessions)
    }

    pub fn read_only_sessions(&self) -> usize {
        BOUND_COUNT.clamp_usize(self.read_only_sessions)
    }

    pub fn max_open_streams(&self) -> usize {
        BOUND_COUNT.clamp_usize(self.max_open_streams)
    }

    pub fn agent_job_timeout_minutes(&self) -> u32 {
        BOUND_MINUTES.clamp_u32(self.agent_job_timeout_minutes)
    }

    pub fn action_timeout(&self) -> Duration {
        seconds(BOUND_TIMEOUT_SECONDS, self.action_timeout_seconds)
    }

    pub fn git_push_timeout(&self) -> Duration {
        seconds(BOUND_TIMEOUT_SECONDS, self.git_push_timeout_seconds)
    }

    pub fn unity_refresh_timeout(&self) -> Duration {
        seconds(BOUND_TIMEOUT_SECONDS, self.unity_refresh_timeout_seconds)
    }

    pub fn detail_retention_days(&self) -> u32 {
        BOUND_DAYS_OR_ZERO.clamp_u32(self.detail_retention_days)
    }
}

impl Default for GatewayConfig {
    fn default() -> Self {
        GatewayConfig {
            max_live_sessions: Self::default_max_live_sessions(),
            read_only_sessions: Self::default_read_only_sessions(),
            max_open_streams: Self::default_max_open_streams(),
            agent_job_timeout_minutes: Self::default_agent_job_timeout_minutes(),
            action_timeout_seconds: Self::default_action_timeout_seconds(),
            git_push_timeout_seconds: Self::default_git_push_timeout_seconds(),
            unity_refresh_timeout_seconds: Self::default_unity_refresh_timeout_seconds(),
            detail_retention_days: Self::default_detail_retention_days(),
        }
    }
}
