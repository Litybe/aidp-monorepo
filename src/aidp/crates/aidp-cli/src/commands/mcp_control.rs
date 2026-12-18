//! `aidp mcp control`: the daemon's read and launch routes as a stdio MCP server, so an agent can drive AIDP.

use super::mcp_rag::{
    daemon_base_url, non_empty_env, respond_line, serve, text_result, LineHandler,
};
use super::CommandOutput;
use crate::models::constants::mcp_control::*;
use crate::models::control_arguments::ControlArguments;
use crate::models::control_request::ControlRequest;
use crate::models::http_failure::HttpFailure;
use crate::models::json_rpc_response::JsonRpcResponse;
use crate::models::tool_call_params::ToolCallParams;
use aidp_memory::models::constants::remote::{BEARER_PREFIX, ENV_UI_TOKEN};
use serde_json::{json, Value};
use std::io::Read;
use std::time::Duration;

const AUTHORIZATION: &str = "Authorization";
const CODE_INVALID_PARAMS: i32 = crate::models::constants::mcp_rag::CODE_INVALID_PARAMS;

/// Where the tools send their HTTP calls.
pub trait ControlBackend {
    fn call(&self, request: &ControlRequest) -> Result<Value, HttpFailure>;
}

/// The running daemon over HTTP.
pub struct HttpBackend {
    base_url: String,
    token: Option<String>,
}

impl ControlBackend for HttpBackend {
    fn call(&self, request: &ControlRequest) -> Result<Value, HttpFailure> {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(CONNECT_TIMEOUT_MS))
            .timeout_read(Duration::from_secs(READ_TIMEOUT_SECS))
            .build();
        let mut call = agent.request(
            request.method,
            &format!("{}{}", self.base_url, request.path),
        );
        for (key, value) in &request.query {
            call = call.query(key, value);
        }
        if let Some(token) = &self.token {
            call = call.set(AUTHORIZATION, &format!("{BEARER_PREFIX}{token}"));
        }
        let outcome = match &request.body {
            Some(body) => call.send_json(body),
            None => call.call(),
        };
        match outcome {
            Ok(response) => {
                let mut text = String::new();
                response
                    .into_reader()
                    .take(MAX_REPLY_BYTES)
                    .read_to_string(&mut text)
                    .map_err(|error| failure(0, error.to_string()))?;
                Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
            }
            Err(ureq::Error::Status(status, response)) => {
                let mut text = String::new();
                let _ = response
                    .into_reader()
                    .take(MAX_ERROR_BYTES)
                    .read_to_string(&mut text);
                Err(failure(status, text))
            }
            Err(error) => Err(failure(0, error.to_string())),
        }
    }
}

fn failure(status: u16, message: String) -> HttpFailure {
    HttpFailure { status, message }
}

/// The JSON-RPC handling of the control server, apart from its transport.
pub struct McpControlServer<'a> {
    pub backend: &'a dyn ControlBackend,
}

impl LineHandler for McpControlServer<'_> {
    fn handle_line(&self, line: &str) -> Option<String> {
        respond_line(line, SERVER_NAME, &tools_list_result(), &|id, params| {
            self.call_tool(id, params)
        })
    }
}

impl McpControlServer<'_> {
    fn call_tool(&self, id: Value, params: Value) -> JsonRpcResponse {
        let call: ToolCallParams = match serde_json::from_value(params) {
            Ok(call) => call,
            Err(error) => {
                return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, error.to_string())
            }
        };
        if !TOOLS.iter().any(|tool| tool.name == call.name) {
            return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, UNKNOWN_TOOL);
        }
        let arguments: ControlArguments =
            match serde_json::from_value(if call.arguments.is_null() {
                json!({})
            } else {
                call.arguments
            }) {
                Ok(arguments) => arguments,
                Err(error) => {
                    return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, error.to_string())
                }
            };
        let (text, is_error) = match self.run_tool(&call.name, &arguments) {
            Ok(value) => (truncate(&value), false),
            Err(message) => (message, true),
        };
        text_result(id, text, is_error)
    }

    fn fetch(&self, request: ControlRequest) -> Result<Value, String> {
        self.backend
            .call(&request)
            .map_err(|error| error.to_string())
    }

    fn run_tool(&self, name: &str, arguments: &ControlArguments) -> Result<Value, String> {
        let limit = arguments.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        match name {
            TOOL_HEALTH => self.fetch(get(HEALTH_PATH)),
            TOOL_UPDATE_STATUS => self.fetch(get(UPDATE_PATH)),
            TOOL_UPDATE_APPLY => {
                let when = required(&arguments.when, "when")?;
                if !WHEN_VALUES.contains(&when) {
                    return Err(format!("when must be one of {WHEN_VALUES:?}"));
                }
                self.fetch(post(UPDATE_APPLY_PATH, json!({ "when": when })))
            }
            TOOL_SESSIONS_LIST => {
                let mut request = get(SESSIONS_PATH);
                request.query.push(("limit", limit.to_string()));
                if let Some(status) = &arguments.status {
                    request
                        .query
                        .push(("status", safe(status, "status")?.to_string()));
                }
                self.fetch(request).map(|value| cap_list(value, limit))
            }
            TOOL_SESSION_GET => {
                let path = format!("{SESSIONS_PATH}/{}", safe_id(arguments)?);
                let session = self.fetch(get(&path))?;
                let events = self.fetch(get(&format!("{path}/{EVENTS_SEGMENT}")))?;
                let events = events.as_array().cloned().unwrap_or_default();
                let total = events.len();
                let tail = events[total.saturating_sub(EVENTS_TAIL)..].to_vec();
                Ok(json!({ "session": session, "eventsTotal": total, "events": tail }))
            }
            TOOL_SESSION_START => self.start_session(arguments),
            TOOL_SESSION_SEND => {
                let path = format!("{SESSIONS_PATH}/{}/{REPLY_SEGMENT}", safe_id(arguments)?);
                let text = required(&arguments.prompt, "prompt")?;
                self.fetch(post(&path, json!({ "text": text })))
            }
            TOOL_RUNS_LIST => self
                .fetch(get(RUNS_PATH))
                .map(|value| cap_list(value, limit)),
            TOOL_RUN_GET => self.fetch(get(&format!("{RUNS_PATH}/{}", safe_id(arguments)?))),
            TOOL_TICKETS_LIST => {
                let mut request = get(TICKETS_PATH);
                request.query.push(("limit", limit.to_string()));
                if let Some(state) = &arguments.state {
                    request
                        .query
                        .push(("status", safe(state, "state")?.to_string()));
                }
                self.fetch(request).map(|value| cap_list(value, limit))
            }
            TOOL_FLOWS_LIST => self
                .fetch(get(FLOWS_PATH))
                .map(|value| cap_list(value, limit)),
            TOOL_DIAGNOSTICS => self.fetch(get(DIAGNOSTICS_PATH)),
            TOOL_UNITY_HEALTH => self.unity(UNITY_HEALTH_PATH, arguments, false),
            TOOL_UNITY_ASSET_DEPS => self.unity(UNITY_DEPS_PATH, arguments, true),
            TOOL_UNITY_SPRITES => self.unity(UNITY_SPRITES_PATH, arguments, false),
            TOOL_UNITY_AUDIO => self.unity(UNITY_AUDIO_PATH, arguments, false),
            TOOL_UNITY_PREFABS => self.unity(UNITY_PREFABS_PATH, arguments, false),
            TOOL_UNITY_PREFAB_INSPECT => self.unity(UNITY_PREFAB_PATH, arguments, true),
            TOOL_UNITY_PREFAB_PATCH => self.patch(UNITY_PREFAB_PATCH_PATH, arguments),
            TOOL_UNITY_ANIMS => self.unity(UNITY_ANIMS_PATH, arguments, false),
            TOOL_UNITY_ANIM_INSPECT => self.unity(UNITY_ANIM_PATH, arguments, true),
            TOOL_UNITY_ANIMATORS => self.unity(UNITY_ANIMATORS_PATH, arguments, false),
            TOOL_UNITY_ANIMATOR_INSPECT => self.unity(UNITY_ANIMATOR_PATH, arguments, true),
            TOOL_UNITY_SCRIPTABLES => self.unity(UNITY_SCRIPTABLES_PATH, arguments, false),
            TOOL_UNITY_SCRIPTABLE_TABLE => self.scriptable_table(arguments),
            TOOL_UNITY_SCRIPTABLE_PATCH => self.patch(UNITY_SCRIPTABLE_PATCH_PATH, arguments),
            TOOL_UNITY_SCENES => self.unity(UNITY_SCENES_PATH, arguments, false),
            TOOL_UNITY_PALETTE => self.palette(arguments),
            TOOL_UNITY_BUILD => self.unity(UNITY_BUILD_PATH, arguments, false),
            TOOL_UNITY_PROFILER_RECORD => self.profiler_record(arguments),
            _ => Err(UNKNOWN_TOOL.to_string()),
        }
    }

    /// A `/api/unity/*` inspection route, for `project` (optional) and, with `needs_path`, `path`.
    fn unity(
        &self,
        route: &str,
        arguments: &ControlArguments,
        needs_path: bool,
    ) -> Result<Value, String> {
        let mut request = get(route);
        if let Some(project) = arguments.project.as_deref().filter(|p| !p.is_empty()) {
            request.query.push(("project", project.to_string()));
        }
        if needs_path {
            request
                .query
                .push(("path", required(&arguments.path, "path")?.to_string()));
        }
        self.fetch(request)
    }

    fn palette(&self, arguments: &ControlArguments) -> Result<Value, String> {
        let mut request = get(UNITY_PALETTE_PATH);
        if let Some(project) = arguments.project.as_deref().filter(|p| !p.is_empty()) {
            request.query.push(("project", project.to_string()));
        }
        if let Some(palette) = arguments.palette.as_deref().filter(|p| !p.is_empty()) {
            request.query.push(("palette", palette.to_string()));
        }
        if let Some(file) = arguments.palette_file.as_deref().filter(|p| !p.is_empty()) {
            request.query.push(("palette_file", file.to_string()));
        }
        if let Some(tolerance) = arguments.tolerance {
            request.query.push(("tolerance", tolerance.to_string()));
        }
        self.fetch(request)
    }

    fn profiler_record(&self, arguments: &ControlArguments) -> Result<Value, String> {
        let number = |value: Option<f64>, name: &str| {
            value
                .filter(|v| v.is_finite() && *v >= 0.0)
                .ok_or_else(|| format!("missing or negative argument `{name}`"))
        };
        let mut body = json!({
            "label": arguments.label.as_deref().unwrap_or("mcp"),
            "frame_time_ms": number(arguments.frame_time_ms, "frame_time_ms")?,
            "gc_alloc_kb": number(arguments.gc_alloc_kb, "gc_alloc_kb")?,
        });
        for (key, value) in [("fps", arguments.fps), ("memory_mb", arguments.memory_mb)] {
            if let Some(value) = value {
                body[key] = json!(number(Some(value), key)?);
            }
        }
        if let Some(calls) = arguments.draw_calls {
            body["draw_calls"] = json!(calls);
        }
        if let Some(project) = arguments.project.as_deref().filter(|p| !p.is_empty()) {
            body["project"] = json!(project);
        }
        self.fetch(post(UNITY_PROFILER_SNAPSHOT_PATH, body))
    }

    fn scriptable_table(&self, arguments: &ControlArguments) -> Result<Value, String> {
        let mut request = get(UNITY_SCRIPTABLE_TABLE_PATH);
        if let Some(project) = arguments.project.as_deref().filter(|p| !p.is_empty()) {
            request.query.push(("project", project.to_string()));
        }
        request
            .query
            .push(("script", required(&arguments.script, "script")?.to_string()));
        self.fetch(request)
    }

    fn patch(&self, route: &str, arguments: &ControlArguments) -> Result<Value, String> {
        let patches = arguments
            .patches
            .as_ref()
            .filter(|patches| patches.as_array().is_some_and(|list| !list.is_empty()))
            .ok_or("missing argument `patches`")?;
        let mut body = json!({
            "path": required(&arguments.path, "path")?,
            "patches": patches,
            "dry_run": arguments.dry_run.unwrap_or(false),
        });
        if let Some(project) = arguments.project.as_deref().filter(|p| !p.is_empty()) {
            body["project"] = json!(project);
        }
        self.fetch(post(route, body))
    }

    fn start_session(&self, arguments: &ControlArguments) -> Result<Value, String> {
        let cwd = required(&arguments.cwd, "cwd")?;
        let prompt = required(&arguments.prompt, "prompt")?;
        let projects = self.fetch(get(PROJECTS_PATH))?;
        let wanted = normalize_path(cwd);
        let project_id = projects
            .as_array()
            .and_then(|projects| {
                projects.iter().find(|project| {
                    project["path"]
                        .as_str()
                        .is_some_and(|path| normalize_path(path) == wanted)
                })
            })
            .and_then(|project| project["id"].as_str())
            .ok_or_else(|| format!("no registered project has the checkout {cwd}"))?;
        let mut body =
            json!({ "projectId": project_id, "engine": ENGINE_PROMPT, "prompt": prompt });
        if let Some(provider) = &arguments.provider {
            body["provider"] = json!(safe(provider, "provider")?);
        }
        if let Some(model) = &arguments.model {
            body["model"] = json!(safe(model, "model")?);
        }
        self.fetch(post(SESSIONS_PATH, body))
    }
}

fn get(path: &str) -> ControlRequest {
    ControlRequest {
        method: METHOD_GET,
        path: path.to_string(),
        query: Vec::new(),
        body: None,
    }
}

fn post(path: &str, body: Value) -> ControlRequest {
    ControlRequest {
        method: METHOD_POST,
        path: path.to_string(),
        query: Vec::new(),
        body: Some(body),
    }
}

fn required<'a>(value: &'a Option<String>, name: &str) -> Result<&'a str, String> {
    value
        .as_deref()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("missing argument `{name}`"))
}

fn safe<'a>(value: &'a str, name: &str) -> Result<&'a str, String> {
    let allowed = |character: char| character.is_ascii_alphanumeric() || "._:-".contains(character);
    if !value.is_empty() && value.chars().all(allowed) && !value.contains("..") && value != "." {
        Ok(value)
    } else {
        Err(format!(
            "invalid `{name}`: only letters, digits and . _ : - are allowed"
        ))
    }
}

fn safe_id(arguments: &ControlArguments) -> Result<&str, String> {
    safe(required(&arguments.id, "id")?, "id")
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// The first `limit` entries of a list answer: a bare array or `{ "entries": [...] }`.
fn cap_list(mut value: Value, limit: usize) -> Value {
    let list = match &mut value {
        Value::Array(list) => Some(list),
        Value::Object(map) => map.get_mut(ENTRIES_KEY).and_then(Value::as_array_mut),
        _ => None,
    };
    if let Some(list) = list {
        list.truncate(limit);
    }
    value
}

/// The JSON as text, cut to [`MAX_TEXT_CHARS`] characters with a marker giving the full size.
fn truncate(value: &Value) -> String {
    let text = serde_json::to_string(value).unwrap_or_default();
    let total = text.chars().count();
    if total <= MAX_TEXT_CHARS {
        return text;
    }
    let mut cut: String = text.chars().take(MAX_TEXT_CHARS).collect();
    cut.push_str(&format!("{TRUNCATED_MARKER}{total} chars in all]"));
    cut
}

fn tools_list_result() -> Value {
    let tools: Vec<Value> = TOOLS
        .iter()
        .map(|tool| {
            json!({
                "name": tool.name,
                "description": tool.description,
                "inputSchema": serde_json::from_str::<Value>(tool.schema).unwrap_or(Value::Null),
            })
        })
        .collect();
    json!({ "tools": tools })
}

/// Runs `aidp mcp control` until stdin closes.
pub fn run(daemon_url: Option<String>) -> anyhow::Result<CommandOutput> {
    let backend = HttpBackend {
        base_url: daemon_base_url(daemon_url),
        token: non_empty_env(ENV_UI_TOKEN),
    };
    let server = McpControlServer { backend: &backend };
    serve(std::io::stdin().lock(), std::io::stdout().lock(), &server)?;
    Ok(CommandOutput::empty())
}

#[cfg(test)]
#[path = "../../tests/unit/mcp_control_tests.rs"]
mod tests;
