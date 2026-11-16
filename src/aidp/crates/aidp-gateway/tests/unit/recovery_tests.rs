use super::*;
use serde_json::json;

const OTHER_EVENT: &str = "run.started";

#[test]
fn a_session_end_wakes_the_flows_with_its_session_id() {
    let event = json!({ "type": EVENT_SESSION_ENDED, "data": { "sessionId": "s-1" } });

    assert_eq!(wake_owner(&event), Some(Some("s-1".to_string())));
}

#[test]
fn a_run_end_wakes_the_flows_with_its_run_id() {
    let event = json!({ "type": EVENT_RUN_ENDED, "data": { "runId": "r-1" } });

    assert_eq!(wake_owner(&event), Some(Some("r-1".to_string())));
}

#[test]
fn a_run_end_without_an_id_still_wakes_every_flow() {
    let event = json!({ "type": EVENT_RUN_ENDED, "data": {} });

    assert_eq!(wake_owner(&event), Some(None));
}

#[test]
fn other_events_do_not_wake_the_flows() {
    let event = json!({ "type": OTHER_EVENT, "data": { "runId": "r-1" } });

    assert_eq!(wake_owner(&event), None);
}
