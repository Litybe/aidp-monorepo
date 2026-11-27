use std::collections::BTreeMap;

use super::rate_window_signal::RateWindowSignal;

/// What is known about quota at one instant: the subscription windows and the cooldown ends.
#[derive(Debug, Clone, Default)]
pub struct ProviderSignals {
    pub now_ms: i64,
    pub windows: Vec<RateWindowSignal>,
    pub cooldowns: BTreeMap<String, i64>,
}
