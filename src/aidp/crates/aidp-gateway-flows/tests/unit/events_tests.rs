use super::*;
use aidp_flows::FlowDef;

#[test]
fn a_run_event_keeps_its_wire_keys() {
    let state = FlowState::new("LOC-1", FlowDef::default());
    let wire = payload(&state, Some("code"), None);
    assert_eq!(
        wire,
        serde_json::json!({
            "key": "LOC-1",
            "flow": "",
            "version": 0,
            "status": state.status.as_wire(),
            "current": null,
            "step": "code",
            "phase": null,
            "detail": null,
        })
    );
    assert_eq!(wire[FIELD_KEY], "LOC-1");
    assert!(wire.get(FIELD_STATUS).is_some() && wire.get(FIELD_CURRENT).is_some());
}
