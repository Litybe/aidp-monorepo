use aidp_gateway_base::models::constants::session_events::{MAX_LIVE_EVENTS, MAX_LIVE_EVENT_BYTES};
use serde_json::Value;
use std::collections::VecDeque;

/// The most recent events of a running session, bounded by count and bytes. Events carry an
/// absolute index (their position in the session log); older ones are served from the JSONL file.
#[derive(Debug, Default)]
pub struct EventWindow {
    start: usize,
    first: usize,
    recent: VecDeque<(Value, usize)>,
    bytes: usize,
}

impl EventWindow {
    /// An empty window whose first event has absolute index `first`: a relaunched session already logged that many.
    pub fn starting_at(first: usize) -> Self {
        Self {
            start: first,
            first,
            ..Self::default()
        }
    }

    /// Appends `event`, `size` bytes once serialized, then drops the oldest ones while over a bound; the newest always stays.
    pub fn push(&mut self, event: Value, size: usize) {
        self.bytes += size;
        self.recent.push_back((event, size));
        while self.recent.len() > 1
            && (self.recent.len() > MAX_LIVE_EVENTS || self.bytes > MAX_LIVE_EVENT_BYTES)
        {
            if let Some((_, dropped)) = self.recent.pop_front() {
                self.bytes -= dropped;
                self.first += 1;
            }
        }
    }

    /// Events pushed so far, evicted ones included.
    pub fn total(&self) -> usize {
        self.first + self.recent.len()
    }

    /// Absolute index of the oldest event still in memory.
    pub fn first_index(&self) -> usize {
        self.first
    }

    /// True while every event pushed is still in memory.
    pub fn is_whole(&self) -> bool {
        self.first == self.start
    }

    /// Events in memory.
    pub fn len(&self) -> usize {
        self.recent.len()
    }

    /// True when no event is in memory.
    pub fn is_empty(&self) -> bool {
        self.recent.is_empty()
    }

    /// Up to `limit` events from absolute index `from`; `None` when `from` was evicted.
    pub fn since(&self, from: usize, limit: usize) -> Option<Vec<Value>> {
        if from < self.first {
            return None;
        }
        Some(
            self.recent
                .iter()
                .skip(from - self.first)
                .take(limit)
                .map(|(event, _)| event.clone())
                .collect(),
        )
    }

    /// Every event in memory, oldest first.
    pub fn snapshot(&self) -> Vec<Value> {
        self.recent.iter().map(|(event, _)| event.clone()).collect()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/event_window_tests.rs"]
mod tests;
