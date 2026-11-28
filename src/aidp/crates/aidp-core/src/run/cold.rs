//! Splits what never changes after a run's launch from the rows rewritten at every stage change,
//! and joins it back on a full read. The one place that knows which keys are cold.

use super::RunState;
use crate::models::constants::run_cold::{
    COLD_STATE_KEYS, EMPTY_COLD_STATE, NATIVE_REQUEST_KEY, NO_REQUEST,
};
use anyhow::Context;
use serde_json::{Map, Value};

/// A run row cut into its hot columns and its cold row.
pub struct Split {
    pub data: String,
    pub native: Option<String>,
    /// The request text of the given view, `null` when it holds none; `None` when no view is given.
    pub request: Option<String>,
    pub state: String,
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(items) => items.is_empty(),
        Value::Object(members) => members.is_empty(),
        _ => false,
    }
}

/// The cold state text normalised for comparison: no empty member, whatever the key order.
pub fn cold_state_value(text: Option<&str>) -> Value {
    let mut members = text
        .and_then(|text| serde_json::from_str::<Map<String, Value>>(text).ok())
        .unwrap_or_default();
    members.retain(|_, value| !is_empty(value));
    Value::Object(members)
}

/// Cuts `state` and the daemon view `native` into hot text and cold text.
pub fn split(state: &RunState, native: Option<&str>) -> anyhow::Result<Split> {
    let Value::Object(mut hot) =
        serde_json::to_value(state).context("serializing the run state")?
    else {
        anyhow::bail!("a run state is not a JSON object");
    };
    let mut cold = Map::new();
    for key in COLD_STATE_KEYS {
        if let Some(value) = hot.remove(key) {
            if !is_empty(&value) {
                cold.insert(key.to_string(), value);
            }
        }
    }
    let (native, request) = match native.map(split_request) {
        Some((hot_native, request)) => (
            Some(hot_native),
            Some(request.unwrap_or_else(|| NO_REQUEST.to_string())),
        ),
        None => (None, None),
    };
    Ok(Split {
        data: Value::Object(hot).to_string(),
        native,
        request,
        state: Value::Object(cold).to_string(),
    })
}

fn split_request(native: &str) -> (String, Option<String>) {
    let Ok(Value::Object(mut members)) = serde_json::from_str::<Value>(native) else {
        return (native.to_string(), None);
    };
    match members.remove(NATIVE_REQUEST_KEY) {
        Some(request) => (
            Value::Object(members).to_string(),
            Some(request.to_string()),
        ),
        None => (native.to_string(), None),
    }
}

/// The daemon view text with its request put back.
pub fn join_native(native: Option<String>, request: Option<&str>) -> Option<String> {
    let native = native?;
    let Some(request) = request.filter(|request| *request != NO_REQUEST) else {
        return Some(native);
    };
    let Some(body) = native.strip_suffix('}') else {
        return Some(native);
    };
    let separator = if body.trim_end().ends_with('{') {
        ""
    } else {
        ","
    };
    Some(format!(
        "{body}{separator}\"{NATIVE_REQUEST_KEY}\":{request}}}"
    ))
}

/// The state document of a run with its cold keys put back.
pub fn join_state(data: &str, cold: Option<&str>) -> anyhow::Result<RunState> {
    let mut document: Value = serde_json::from_str(data).context("parsing a stored run state")?;
    if let (Some(members), Value::Object(cold)) = (
        document.as_object_mut(),
        cold_state_value(cold.filter(|cold| *cold != EMPTY_COLD_STATE)),
    ) {
        members.extend(cold);
    }
    serde_json::from_value(document).context("parsing a stored run state")
}
