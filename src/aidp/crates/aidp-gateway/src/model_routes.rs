//! `/api/memory/model` and `/api/embed`: start, stop and use the one embedding model of the daemon.
//!
//! Errors use the flat `{ "error", "code" }` shape with the codes `model_missing` and `model_stopped`.

use crate::app_state::App;
use crate::models::constants::routes::MEMORY_SEGMENT;
use crate::models::model_error_body::ModelErrorBody;
use crate::models::model_patch_body::ModelPatchBody;
use crate::models::model_queued::ModelQueued;
use aidp_gateway_base::models::api_error::ApiError;
use aidp_gateway_base::models::api_error::Reply;
use aidp_gateway_base::models::constants::http_status::{STATUS_ACCEPTED, STATUS_OK};
use aidp_gateway_base::models::constants::model_service::{
    CODE_MODEL_STOPPED, RELOAD_WAIT_SECS, SEGMENT_EMBED, SEGMENT_EMBED_PENDING, SEGMENT_MODEL,
};
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_gateway_base::path_segments::api_segments;
use aidp_gateway_base::request_body::parse_body;
use aidp_memory::models::constants::remote::EMBED_MAX_TEXTS;
use aidp_memory::models::embed_request::EmbedRequest;
use aidp_memory::models::embed_response::EmbedResponse;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use tiny_http::Method;

fn json_reply(status: u16, body: &impl Serialize) -> Reply {
    (status, serde_json::to_value(body).unwrap_or(Value::Null))
}

fn failure(status: ApiStatus, code: &str, message: impl ToString) -> Reply {
    json_reply(
        status.status(),
        &ModelErrorBody {
            error: message.to_string(),
            code: code.to_string(),
        },
    )
}

fn start(app: &App) -> Reply {
    if !app.memory.model().start() {
        return failure(
            ApiStatus::Conflict,
            "model_missing",
            "the embedding model is not installed",
        );
    }
    json_reply(STATUS_ACCEPTED, &app.memory.model().status())
}

fn stop(app: &App) -> Reply {
    app.memory.model().stop();
    json_reply(STATUS_OK, &app.memory.model().status())
}

fn patch(app: &App, body: &Value) -> Reply {
    let patch: ModelPatchBody = match parse_body(body.clone()) {
        Ok(patch) => patch,
        Err(error) => return error.reply(),
    };
    match app.memory.model().set_autostart(patch.autostart) {
        Ok(()) => json_reply(STATUS_OK, &app.memory.model().status()),
        Err(error) => ApiError::new(ApiStatus::Io, error).reply(),
    }
}

fn embed_pending(app: &App) -> Reply {
    if app.memory.embedder().is_none() {
        return failure(
            ApiStatus::Conflict,
            CODE_MODEL_STOPPED,
            "the embedding model is not running",
        );
    }
    app.memory.enqueue_embed_pending();
    json_reply(STATUS_ACCEPTED, &ModelQueued { queued: true })
}

fn embed(app: &App, body: &Value) -> Reply {
    let request: EmbedRequest = match parse_body(body.clone()) {
        Ok(request) => request,
        Err(error) => return error.reply(),
    };
    if request.texts.len() > EMBED_MAX_TEXTS {
        return failure(
            ApiStatus::BadRequest,
            "batch_too_large",
            format!("at most {EMBED_MAX_TEXTS} texts per call"),
        );
    }
    let Some(embedder) = app
        .memory
        .model()
        .embedder_waiting(std::time::Duration::from_secs(RELOAD_WAIT_SECS))
    else {
        return failure(
            ApiStatus::Conflict,
            CODE_MODEL_STOPPED,
            "the embedding model is not running",
        );
    };
    let texts: Vec<&str> = request.texts.iter().map(String::as_str).collect();
    match embedder.embed(&texts) {
        Ok(vectors) => json_reply(
            STATUS_OK,
            &EmbedResponse {
                model: embedder.model_id().to_string(),
                dim: embedder.dim(),
                vectors,
            },
        ),
        Err(error) => ApiError::new(ApiStatus::Internal, error).reply(),
    }
}

/// Answers the model routes; `None` for any other path.
pub fn handle(
    app: &App,
    method: &Method,
    path: &str,
    _query: &HashMap<String, String>,
    body: &Value,
) -> Option<Reply> {
    let segments = api_segments(path);
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    match (method, segments.as_slice()) {
        (Method::Post, [SEGMENT_EMBED]) => Some(embed(app, body)),
        (Method::Get, [MEMORY_SEGMENT, SEGMENT_MODEL]) => {
            Some(json_reply(STATUS_OK, &app.memory.model().status()))
        }
        (Method::Patch, [MEMORY_SEGMENT, SEGMENT_MODEL]) => Some(patch(app, body)),
        (Method::Post, [MEMORY_SEGMENT, SEGMENT_MODEL, action]) => match *action {
            "start" => Some(start(app)),
            "stop" => Some(stop(app)),
            SEGMENT_EMBED_PENDING => Some(embed_pending(app)),
            _ => None,
        },
        _ => None,
    }
}
