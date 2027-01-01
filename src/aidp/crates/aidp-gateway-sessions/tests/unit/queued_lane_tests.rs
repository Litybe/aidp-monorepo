use super::*;
use serde_json::{json, Value};

fn lane_of(request: Value) -> (Option<String>, Option<String>) {
    let lane = QueuedLane::deserialize(&request).unwrap_or_default();
    (lane.permission_mode, lane.shared_writer_group)
}

#[test]
fn a_stored_request_gives_its_permission_mode_and_writer_group() {
    let request = json!({"permissionMode": "plan", "sharedWriterGroup": "g", "projectId": "p"});

    assert_eq!(
        lane_of(request),
        (Some("plan".to_string()), Some("g".to_string()))
    );
}

#[test]
fn a_wrong_typed_permission_mode_drops_the_whole_lane() {
    let request = json!({"permissionMode": 3, "sharedWriterGroup": "g"});

    assert_eq!(lane_of(request), (None, None));
}

#[test]
fn an_empty_request_asks_for_no_lane() {
    assert_eq!(lane_of(json!({})), (None, None));
}
