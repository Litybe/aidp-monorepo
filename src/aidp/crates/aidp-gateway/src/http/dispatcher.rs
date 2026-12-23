//! The dispatcher.

use super::*;

pub(super) fn route(request: ApiRequest<'_>) -> anyhow::Result<Reply> {
    let ApiRequest {
        app,
        method,
        segs,
        body,
        ..
    } = request;
    Ok(match (method.clone(), segs) {
        (Method::Get, ["dispatcher"]) => Reply::Json(STATUS_OK, app.dispatcher.state_json()),
        (Method::Get, ["dispatcher", "plan"]) => Reply::Json(STATUS_OK, app.dispatcher.plan_only()),
        (Method::Get, ["dispatcher", "budget"]) => {
            Reply::Json(STATUS_OK, app.dispatcher.budget_json())
        }
        (Method::Post, ["dispatcher", "pause"]) => {
            let request: crate::models::DispatcherPauseRequest = match serde_json::from_value(body)
            {
                Ok(request) => request,
                Err(error) => return Ok(err(STATUS_BAD_REQUEST, format!("invalid body: {error}"))),
            };
            let actor = request
                .actor
                .as_deref()
                .unwrap_or(crate::models::constants::dispatcher_pause::DEFAULT_PAUSE_ACTOR);
            dispatcher_pause_reply(app.dispatcher.set_paused(request.paused, actor))
        }
        (Method::Post, ["dispatcher", "resume"]) => {
            dispatcher_pause_reply(app.dispatcher.set_paused(
                false,
                crate::models::constants::dispatcher_pause::DEFAULT_PAUSE_ACTOR,
            ))
        }
        (Method::Post, ["dispatcher", "tick"]) => {
            Reply::Json(STATUS_OK, app.dispatcher.tick_local(ORIGIN_API))
        }

        _ => err(STATUS_NOT_FOUND, ROUTE_NOT_FOUND),
    })
}

/// Answers a pause change with the effective state, or a 500 carrying the error message.
pub(super) fn dispatcher_pause_reply(result: anyhow::Result<bool>) -> Reply {
    match result {
        Ok(paused) => match serde_json::to_value(crate::models::DispatcherPauseResponse { paused })
        {
            Ok(value) => Reply::Json(STATUS_OK, value),
            Err(error) => err(STATUS_INTERNAL, error),
        },
        Err(error) => match error.downcast_ref::<crate::models::ApiRefusal>() {
            Some(refusal) => err(refusal.status.status(), &refusal.message),
            None => err(STATUS_INTERNAL, error),
        },
    }
}
