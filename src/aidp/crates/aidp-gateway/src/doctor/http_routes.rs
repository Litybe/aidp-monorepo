//! `GET /api/flows/:key/doctor` and `GET /api/doctor`: read only.

use super::Doctor;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::constants::http_api::FLOWS_SEGMENT;
use aidp_gateway_base::models::constants::http_status::{
    STATUS_NOT_FOUND, STATUS_OK, STATUS_UNAVAILABLE,
};
use aidp_gateway_flows::flows::FlowEngine;
use serde_json::{json, Value};
use std::sync::Arc;
use tiny_http::Method;

const DOCTOR_SEGMENT: &str = "doctor";
const UNAVAILABLE: &str = "doctor unavailable: no flow engine";

/// Answers the doctor routes; `None` for any other path or method.
pub fn handle(
    doctor: Option<&Arc<Doctor>>,
    flows: Option<&Arc<FlowEngine>>,
    method: &Method,
    path: &str,
) -> Option<(u16, Value)> {
    if *method != Method::Get {
        return None;
    }
    let segments: Vec<String> =
        aidp_gateway_base::path_segments::split(aidp_gateway_base::path_segments::route_path(path));
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let key = match segments.as_slice() {
        [DOCTOR_SEGMENT] => None,
        [FLOWS_SEGMENT, key, DOCTOR_SEGMENT] => Some(*key),
        _ => return None,
    };
    let Some(doctor) = doctor else {
        return Some(ApiError::refused(
            STATUS_UNAVAILABLE,
            UNAVAILABLE.to_string(),
        ));
    };
    let settings = doctor.settings();
    let Some(key) = key else {
        return Some((
            STATUS_OK,
            json!({ "settings": settings, "incidents": doctor.incidents() }),
        ));
    };
    let incidents = doctor.incidents_for(key);
    let known = flows.is_some_and(|engine| engine.get(key).is_ok());
    if incidents.is_empty() && !known {
        return Some(ApiError::refused(
            STATUS_NOT_FOUND,
            format!("no flow run for `{key}`"),
        ));
    }
    Some((
        STATUS_OK,
        json!({ "key": key, "enabled": settings.enabled, "incidents": incidents }),
    ))
}

#[cfg(test)]
#[path = "../../tests/unit/doctor_http_tests.rs"]
mod tests;
