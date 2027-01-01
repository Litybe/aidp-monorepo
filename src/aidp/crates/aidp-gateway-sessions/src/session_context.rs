//! Pure readers of the session stream: context usage and compactions.

use crate::models::constants::session_context::{
    DEFAULT_CONTEXT_WINDOW, EXTENDED_CONTEXT_MARKERS, EXTENDED_CONTEXT_WINDOW,
};
use aidp_gateway_base::models::context_usage::ContextUsage;

/// Context window of a model: the extended one when its name says so, else a conservative default.
pub fn context_window(model: &str) -> u64 {
    let lower = model.to_lowercase();
    if EXTENDED_CONTEXT_MARKERS
        .iter()
        .any(|marker| lower.contains(marker))
    {
        EXTENDED_CONTEXT_WINDOW
    } else {
        DEFAULT_CONTEXT_WINDOW
    }
}

/// Context usage of `tokens`; the announced `window` wins over the one derived from `model`.
pub fn context_usage(
    tokens: u64,
    model: Option<&str>,
    window: Option<u64>,
    previous: Option<&ContextUsage>,
) -> ContextUsage {
    let window = window
        .filter(|announced| *announced > 0)
        .unwrap_or_else(|| context_window(model.unwrap_or_default()));
    let percent = ((tokens as f64 / window as f64) * 1000.0).round() / 10.0;
    ContextUsage {
        tokens,
        window,
        percent,
        compactions: previous.map_or(0, |p| p.compactions),
        last_compacted_at: previous.and_then(|p| p.last_compacted_at),
    }
}

/// Records one compaction, keeping the last known fill.
pub fn record_compaction(context: &mut Option<ContextUsage>, at_ms: i64) {
    let current = context.get_or_insert_with(|| ContextUsage {
        tokens: 0,
        window: DEFAULT_CONTEXT_WINDOW,
        percent: 0.0,
        compactions: 0,
        last_compacted_at: None,
    });
    current.compactions += 1;
    current.last_compacted_at = Some(at_ms);
}

#[cfg(test)]
#[path = "../tests/unit/session_context_tests.rs"]
mod tests;
