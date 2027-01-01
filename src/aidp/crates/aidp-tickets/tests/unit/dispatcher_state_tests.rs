use super::*;

/// Pins `BudgetState`'s exact serialized key set — including the
/// digit-boundary camelCase renames (`utilization_5h` ->
/// `"utilization5h"`, not `"utilization5H"` or `"utilization_5h"`) that
/// `index.rs`'s reader and `GET /api/dispatcher` both depend on.
#[test]
fn budget_state_key_set_is_stable() {
    let value = serde_json::to_value(BudgetState::default()).unwrap();
    let obj = value
        .as_object()
        .expect("BudgetState serializes to an object");
    let mut keys: Vec<&str> = obj.keys().map(String::as_str).collect();
    keys.sort_unstable();

    let mut expected = vec![
        "verdict",
        "maxLaunches",
        "why",
        "utilization5h",
        "utilization7d",
        "limit5h",
        "limit7d",
        "reserve5h",
        "reserve7d",
        "unreflected",
        "resetsAt5h",
        "waitWindow",
        "observedAt",
        "activeProvider",
        "fallbackFrom",
        "providers",
    ];
    expected.sort_unstable();

    assert_eq!(keys, expected);
}

/// A lot-9a `dispatcher.json` (no `"budget"` key at all) must still
/// deserialize, falling back to `BudgetState::default()` for that one
/// field instead of failing the whole `DispatcherState` and dropping an
/// in-flight wait.
#[test]
fn dispatcher_state_without_budget_key_still_deserializes() {
    let legacy = serde_json::json!({
        "mode": "normal",
        "paused": false,
        "waitUntil": null,
        "lastTickAt": "2026-09-14T00:00:00Z",
        "lastReason": "",
        "slots": { "used": 0, "max": 2 },
        "running": [],
        "lastPlan": { "launched": [], "skipped": [] }
    });

    let state: DispatcherState = serde_json::from_value(legacy).unwrap();
    assert_eq!(state.budget, BudgetState::default());
}

#[test]
fn a_verdict_keeps_its_wire_spelling_and_an_unknown_one_still_loads() {
    for label in ["allow", "conservative", "wait", "paused", ""] {
        let mut value = serde_json::to_value(BudgetState::default()).unwrap();
        value["verdict"] = label.into();
        let state: BudgetState = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(state).unwrap(), value);
    }
    let mut value = serde_json::to_value(BudgetState::default()).unwrap();
    value["verdict"] = "later".into();
    let state: BudgetState = serde_json::from_value(value).unwrap();
    assert_eq!(state.verdict, None);
}

#[test]
fn the_mode_and_wait_window_keep_their_wire_spellings_and_unknown_ones_still_load() {
    for (label, mode, window) in [
        ("waiting", Some(DispatcherMode::Waiting), Some("5h")),
        ("paused", Some(DispatcherMode::Paused), Some("7d")),
        ("", None, None),
    ] {
        let mut wire = serde_json::to_value(DispatcherState::default()).unwrap();
        wire["mode"] = label.into();
        wire["budget"]["waitWindow"] = window.into();
        let state: DispatcherState = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(state.mode, mode);
        assert_eq!(serde_json::to_value(&state).unwrap(), wire);
    }
    let mut wire = serde_json::to_value(DispatcherState::default()).unwrap();
    wire["mode"] = "hibernating".into();
    wire["budget"]["waitWindow"] = "30d".into();
    let state: DispatcherState = serde_json::from_value(wire).unwrap();
    assert_eq!(state.mode, None);
    assert_eq!(state.budget.wait_window, None);
}

#[test]
fn a_budget_without_a_wait_window_key_still_loads() {
    let mut value = serde_json::to_value(BudgetState::default()).unwrap();
    value.as_object_mut().unwrap().remove("waitWindow");
    let state: BudgetState = serde_json::from_value(value).unwrap();
    assert_eq!(state.wait_window, None);
}
