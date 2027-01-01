//! Publishes the run's lifecycle on the bus: `flow.started`,
//! `flow.step_changed`, `flow.waiting_you` and `flow.ended`.

use crate::models::flow_event_payload::FlowEventPayload;
use aidp_flows::{FlowEvent, FlowState};
use aidp_gateway_base::bus::Bus;
use serde_json::Value;

pub const FIELD_KEY: &str = "key";
pub const FIELD_STATUS: &str = "status";
pub const FIELD_CURRENT: &str = "current";

/// The bus payload of a run event, built from the run's state after the transition.
pub fn payload(state: &FlowState, step: Option<&str>, detail: Option<&str>) -> Value {
    let phase = step
        .and_then(|rid| state.steps.get(rid))
        .and_then(|step_state| step_state.phase.clone());
    let payload = FlowEventPayload {
        key: &state.key,
        flow: &state.def.id,
        version: state.def.version,
        status: state.status.as_wire(),
        current: state.current.as_deref(),
        step,
        phase: phase.as_deref(),
        detail,
    };
    serde_json::to_value(payload).unwrap_or_default()
}

/// Emits `event` for the run on `bus` and returns the emitted bus event.
pub fn publish(
    bus: &Bus,
    event: FlowEvent,
    state: &FlowState,
    step: Option<&str>,
    detail: Option<&str>,
) -> Value {
    bus.emit(event.as_wire(), payload(state, step, detail))
}

#[cfg(test)]
#[path = "../../tests/unit/events_tests.rs"]
mod tests;
