//! `/api/update[...]` over the [`Updater`](crate::update::Updater) of the daemon.

use crate::app_state::{shutdown_peer_allowed, App};
use crate::models::constants::update::*;
use crate::update::is_idle;
use aidp_api_types::models::update_apply_request::UpdateApplyRequest;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::constants::http_status::STATUS_ACCEPTED;
use aidp_gateway_base::models::constants::http_status::STATUS_BAD_REQUEST;
use aidp_gateway_base::models::constants::http_status::STATUS_CONFLICT;
use aidp_gateway_base::models::constants::http_status::STATUS_FORBIDDEN;
use aidp_gateway_base::models::constants::http_status::STATUS_OK;
use aidp_gateway_base::path_segments::api_segments;
use serde_json::{json, Value};
use tiny_http::Method;

/// Answers `/api/update[...]`; `None` for any other route. The two POSTs accept loopback peers only.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    body: &Value,
    peer: Option<std::net::IpAddr>,
) -> Option<(u16, Value)> {
    let segments = api_segments(path);
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    let idle = || is_idle(app.sessions.running_count(), app.sessions.queue_depth());
    let status = |code: u16| (code, json!(app.updater.status(idle())));
    match (method, segments.as_slice()) {
        (Method::Get, [SEGMENT_UPDATE]) => Some(status(STATUS_OK)),
        (Method::Post, [SEGMENT_UPDATE, action @ (SEGMENT_DOWNLOAD | "apply")]) => {
            if !shutdown_peer_allowed(peer) {
                return Some(ApiError::refused(
                    STATUS_FORBIDDEN,
                    "update actions are accepted from the loopback address only",
                ));
            }
            if *action == SEGMENT_DOWNLOAD {
                app.updater.spawn_refresh_if_stale(true);
                return Some(status(STATUS_ACCEPTED));
            }
            let Ok(request) = serde_json::from_value::<UpdateApplyRequest>(body.clone()) else {
                return Some(ApiError::refused(
                    STATUS_BAD_REQUEST,
                    "body must be {\"when\": \"idle\" | \"now\"}",
                ));
            };
            Some(match app.updater.request_apply(request.when) {
                Ok(()) => status(STATUS_OK),
                Err(error) => ApiError::refused(STATUS_CONFLICT, error),
            })
        }
        _ => None,
    }
}
