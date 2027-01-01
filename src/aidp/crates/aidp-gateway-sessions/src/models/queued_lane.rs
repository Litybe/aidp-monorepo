use serde::Deserialize;

/// The part of a queued launch's request that picks its workspace lane.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedLane {
    pub permission_mode: Option<String>,
    pub shared_writer_group: Option<String>,
}

#[cfg(test)]
#[path = "../../tests/unit/queued_lane_tests.rs"]
mod tests;
