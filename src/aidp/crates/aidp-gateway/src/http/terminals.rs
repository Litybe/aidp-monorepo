//! The remote-control servers and the daemon-hosted terminals.

use super::*;
use crate::lenient_body::lenient_body;
use crate::models::enums::terminal_error::TerminalError;
use crate::models::terminal_input_request::TerminalInputRequest;
use crate::models::terminal_resize_request::TerminalResizeRequest;

const TERMINAL_NOT_FOUND: &str = "terminal not found";
const DEFAULT_TERMINAL_COLS: u16 = 100;
const DEFAULT_TERMINAL_ROWS: u16 = 30;

/// The 404 of a refused terminal request; the cause goes to the log only.
fn terminal_failure(error: &TerminalError) -> Reply {
    if let Some(cause) = std::error::Error::source(error) {
        tracing::warn!(%error, %cause, "terminal request failed");
    }
    err(STATUS_NOT_FOUND, error)
}

pub(super) fn start_remote_session(app: &Arc<App>, body: Value) -> anyhow::Result<Reply> {
    let request: crate::models::remote_session_request::RemoteSessionRequest =
        match parse_body(body) {
            Ok(request) => request,
            Err(error) => return Ok(api_err(error)),
        };
    Ok(
        match (
            app.projects.get(&request.project_id),
            app.sessions.default_provider(),
        ) {
            (Some(project), Ok(provider)) => Reply::Json(
                STATUS_OK,
                json!(app
                    .remote_sessions
                    .start(&provider, &project, request.name.as_deref())),
            ),
            (Some(_), Err(error)) => api_err(ApiError {
                status: ApiStatus::Config,
                message: error.to_string(),
            }),
            (None, _) => err(STATUS_NOT_FOUND, PROJECT_NOT_FOUND),
        },
    )
}

pub(super) fn stop_remote_session(app: &Arc<App>, id: &str) -> Reply {
    if app.remote_sessions.stop(id) {
        ok()
    } else {
        err(STATUS_NOT_FOUND, "remote session not found")
    }
}

pub(super) fn start_terminal(app: &Arc<App>, body: Value) -> anyhow::Result<Reply> {
    let mut req: crate::terminals::StartTerminalRequest = match parse_body(body) {
        Ok(request) => request,
        Err(error) => return Ok(api_err(error)),
    };
    crate::owned_sessions::resolve_command(&mut req, &app.sessions.providers())?;
    let info = app.terminals.start(req)?;
    if let (false, Some(session_id)) = (info.provider.is_empty(), &info.provider_session_id) {
        if let Err(error) = crate::owned_sessions::record(
            &app.state_dir,
            &info.provider,
            session_id,
            &info.cwd,
            &info.title,
        ) {
            tracing::warn!(%error, "terminal session ownership not recorded");
        }
    }
    Ok(Reply::Json(STATUS_OK, json!(info)))
}

pub(super) fn open_terminal_stream(app: &Arc<App>, id: &str) -> Reply {
    if app.terminals.get(id).is_none() {
        err(STATUS_NOT_FOUND, TERMINAL_NOT_FOUND)
    } else {
        Reply::Stream(Box::new(terminal_stream(app, id)))
    }
}

pub(super) fn write_terminal_input(app: &Arc<App>, id: &str, body: Value) -> anyhow::Result<Reply> {
    let input: TerminalInputRequest = lenient_body(&body);
    let bytes = if let Some(b64) = input.b64 {
        crate::terminals::decode_b64(&b64).map_err(|_| anyhow!("invalid base64"))?
    } else if let Some(text) = input.text {
        text.into_bytes()
    } else {
        return Err(anyhow!("b64 or text is required"));
    };
    Ok(match app.terminals.write_input(id, &bytes) {
        Ok(()) => ok(),
        Err(error) => terminal_failure(&error),
    })
}

pub(super) fn resize_terminal(app: &Arc<App>, id: &str, body: Value) -> Reply {
    let size: TerminalResizeRequest = lenient_body(&body);
    let cols = size.cols.unwrap_or(DEFAULT_TERMINAL_COLS);
    let rows = size.rows.unwrap_or(DEFAULT_TERMINAL_ROWS);
    match app.terminals.resize(id, cols, rows) {
        Ok(()) => ok(),
        Err(error) => terminal_failure(&error),
    }
}

pub(super) fn close_terminal(app: &Arc<App>, id: &str) -> Reply {
    if app.terminals.close(id) {
        ok()
    } else {
        err(STATUS_NOT_FOUND, TERMINAL_NOT_FOUND)
    }
}

/// Replays buffered PTY bytes, then streams live chunks and exit over SSE.
fn terminal_stream(app: &Arc<App>, id: &str) -> ChanReader {
    let owner = app.clone();
    let id = id.to_string();
    sse_reader(app, "terminal", Some(id.clone()), move |sink| {
        let Some((replay, alive, exit_code, sub_rx)) = owner.terminals.subscribe(&id) else {
            return;
        };
        if !sink.connected() {
            return;
        }
        if !replay.is_empty()
            && !sink.send(sse(&json!({
                "type": "data",
                "b64": crate::terminals::encode_b64(&replay)
            })))
        {
            return;
        }
        if !alive {
            sink.send(sse(&json!({ "type": "exit", "code": exit_code })));
            return;
        }
        loop {
            match sub_rx.recv_timeout(SSE_PING_POLL) {
                Ok(crate::terminals::TermChunk::Data(bytes)) => {
                    if !sink.send(sse(&json!({
                        "type": "data",
                        "b64": crate::terminals::encode_b64(&bytes)
                    }))) {
                        return;
                    }
                }
                Ok(crate::terminals::TermChunk::Exit(code)) => {
                    sink.send(sse(&json!({ "type": "exit", "code": code })));
                    return;
                }
                Err(RecvTimeoutError::Timeout) => {
                    if !sink.keep_alive() {
                        return;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    })
}
