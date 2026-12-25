use std::collections::BTreeMap;

use super::rate_window_signal::RateWindowSignal;

/// What is known about quota at one instant: the windows each provider reported, the cooldown ends,
/// and for an autonomous launch the providers the budget guard holds, with the end of the hold.
#[derive(Debug, Clone, Default)]
pub struct ProviderSignals {
    pub now_ms: i64,
    pub windows: BTreeMap<String, Vec<RateWindowSignal>>,
    pub cooldowns: BTreeMap<String, i64>,
    pub budget_holds: BTreeMap<String, i64>,
}
