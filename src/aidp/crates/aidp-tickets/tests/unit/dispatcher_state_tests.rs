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
