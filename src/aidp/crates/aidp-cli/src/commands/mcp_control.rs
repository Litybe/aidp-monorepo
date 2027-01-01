//! `aidp mcp control`: the daemon's read and launch routes as a stdio MCP server, so an agent can drive AIDP.

use super::mcp::stdio::{serve, text_result, McpToolServer};
use crate::models::command_output::CommandOutput;
use crate::models::constants::mcp_control::*;
use crate::models::constants::mcp_rag::{CODE_INVALID_PARAMS, UNKNOWN_TOOL};
use crate::models::control_arguments::ControlArguments;
use crate::models::control_request::ControlRequest;
use crate::models::enums::control_method::ControlMethod;
use crate::models::enums::control_tool::ControlTool;
use crate::models::http_failure::HttpFailure;
use crate::models::patch_body::PatchBody;
use crate::models::profiler_snapshot_body::ProfilerSnapshotBody;
use crate::models::session_detail::SessionDetail;
use crate::models::session_reply_body::SessionReplyBody;
use crate::models::session_start_body::SessionStartBody;
use crate::models::tool_spec::ToolSpec;
use crate::models::update_apply_body::UpdateApplyBody;
use aidp_agents::models::json_rpc_response::JsonRpcResponse;
use aidp_api_types::models::enums::update_when::UpdateWhen;
use aidp_daemon_client::{bearer, gateway_url, HEALTH_PATH, UPDATE_PATH};
use aidp_gateway_base::models::constants::engine::ENGINE_PROMPT;
use aidp_gateway_base::routes::{FLOWS, PROJECTS, SESSIONS, TICKETS};
use aidp_util::env::ui_token;
use aidp_util::http::AUTHORIZATION;
use aidp_util::identifier::{is_identifier_character, is_path_segment};
use aidp_util::paths::path_key;
use serde_json::{json, Value};
use std::io::Read;
use std::time::Duration;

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
            request.method.as_str(),
            &format!("{}{}", self.base_url, request.path),
        );
        for (key, value) in &request.query {
            call = call.query(key, value);
        }
        if let Some(value) = self.token.as_deref().and_then(bearer) {
            call = call.set(AUTHORIZATION, &value);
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
                    .map_err(|error| failure(None, error.to_string()))?;
                Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
            }
            Err(ureq::Error::Status(status, response)) => {
                let mut text = String::new();
                let _ = response
                    .into_reader()
                    .take(MAX_ERROR_BYTES)
                    .read_to_string(&mut text);
                Err(failure(Some(status), text))
            }
            Err(error) => Err(failure(None, error.to_string())),
        }
    }
}

fn failure(status: Option<u16>, message: String) -> HttpFailure {
    HttpFailure { status, message }
}

/// The JSON-RPC handling of the control server, apart from its transport.
pub struct McpControlServer<'a> {
    pub backend: &'a dyn ControlBackend,
}

impl McpToolServer for McpControlServer<'_> {
    const NAME: &'static str = SERVER_NAME;
    const TOOLS: &'static [ToolSpec] = &TOOLS;

    fn call_tool(&self, id: Value, name: String, arguments: Value) -> JsonRpcResponse {
        let Some(tool) = ControlTool::from_label(&name) else {
            return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, UNKNOWN_TOOL);
        };
        let arguments = if arguments.is_null() {
            json!({})
        } else {
            arguments
        };
        let arguments: ControlArguments = match serde_json::from_value(arguments) {
            Ok(arguments) => arguments,
            Err(error) => {
                return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, error.to_string())
            }
        };
        let (text, is_error) = match self.run_tool(tool, &arguments) {
            Ok(value) => (truncate(&value), false),
            Err(message) => (message, true),
        };
        text_result(id, text, is_error)
    }
}

impl McpControlServer<'_> {
    fn fetch(&self, request: ControlRequest) -> Result<Value, String> {
        self.backend
            .call(&request)
            .map_err(|error| error.to_string())
    }

    fn submit(&self, path: &str, body: &impl serde::Serialize) -> Result<Value, String> {
        let body = serde_json::to_value(body).map_err(|error| error.to_string())?;
        self.fetch(post(path, body))
    }

    fn run_tool(&self, tool: ControlTool, arguments: &ControlArguments) -> Result<Value, String> {
        let limit = arguments.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
        match tool {
            ControlTool::Health => self.fetch(get(HEALTH_PATH)),
            ControlTool::UpdateStatus => self.fetch(get(UPDATE_PATH)),
            ControlTool::UpdateApply => {
                let when = required(&arguments.when, "when")?;
                let when = UpdateWhen::from_label(when)
                    .ok_or_else(|| format!("when must be one of {:?}", UpdateWhen::LABELS))?;
                self.submit(UPDATE_APPLY_PATH, &UpdateApplyBody { when })
            }
            ControlTool::SessionsList => {
                let mut request = get(SESSIONS);
                request.query.push(("limit", limit.to_string()));
                if let Some(status) = &arguments.status {
                    request
                        .query
                        .push(("status", safe(status, "status")?.to_string()));
                }
                self.fetch(request).map(|value| cap_list(value, limit))
            }
            ControlTool::SessionGet => {
                let path = format!("{SESSIONS}/{}", safe_id(arguments)?);
                let session = self.fetch(get(&path))?;
                let events = self.fetch(get(&format!("{path}/{EVENTS_SEGMENT}")))?;
                let events = events.as_array().cloned().unwrap_or_default();
                let total = events.len();
                let tail = events[total.saturating_sub(EVENTS_TAIL)..].to_vec();
                let detail = SessionDetail {
                    events: tail,
                    events_total: total,
                    session,
                };
                serde_json::to_value(detail).map_err(|error| error.to_string())
            }
            ControlTool::SessionStart => self.start_session(arguments),
            ControlTool::SessionSend => {
                let path = format!("{SESSIONS}/{}/reply", safe_id(arguments)?);
                let text = required(&arguments.prompt, "prompt")?;
                self.submit(&path, &SessionReplyBody { text })
            }
            ControlTool::RunsList => self
                .fetch(get(RUNS_PATH))
                .map(|value| cap_list(value, limit)),
            ControlTool::RunGet => self.fetch(get(&format!("{RUNS_PATH}/{}", safe_id(arguments)?))),
            ControlTool::TicketsList => {
                let mut request = get(TICKETS);
                request.query.push(("limit", limit.to_string()));
                if let Some(state) = &arguments.state {
                    request
                        .query
                        .push(("status", safe(state, "state")?.to_string()));
                }
                self.fetch(request).map(|value| cap_list(value, limit))
            }
            ControlTool::FlowsList => self.fetch(get(FLOWS)).map(|value| cap_list(value, limit)),
            ControlTool::Diagnostics => self.fetch(get(DIAGNOSTICS_PATH)),
            ControlTool::UnityHealth => self.unity(UNITY_HEALTH_PATH, arguments, false),
            ControlTool::UnityAssetDeps => self.unity(UNITY_DEPS_PATH, arguments, true),
            ControlTool::UnitySprites => self.unity(UNITY_SPRITES_PATH, arguments, false),
            ControlTool::UnityAudio => self.unity(UNITY_AUDIO_PATH, arguments, false),
            ControlTool::UnityPrefabs => self.unity(UNITY_PREFABS_PATH, arguments, false),
            ControlTool::UnityPrefabInspect => self.unity(UNITY_PREFAB_PATH, arguments, true),
            ControlTool::UnityPrefabPatch => self.patch(UNITY_PREFAB_PATCH_PATH, arguments),
            ControlTool::UnityAnims => self.unity(UNITY_ANIMS_PATH, arguments, false),
            ControlTool::UnityAnimInspect => self.unity(UNITY_ANIM_PATH, arguments, true),
            ControlTool::UnityAnimators => self.unity(UNITY_ANIMATORS_PATH, arguments, false),
            ControlTool::UnityAnimatorInspect => self.unity(UNITY_ANIMATOR_PATH, arguments, true),
            ControlTool::UnityScriptables => self.unity(UNITY_SCRIPTABLES_PATH, arguments, false),
            ControlTool::UnityScriptableTable => self.scriptable_table(arguments),
            ControlTool::UnityScriptablePatch => self.patch(UNITY_SCRIPTABLE_PATCH_PATH, arguments),
            ControlTool::UnityScenes => self.unity(UNITY_SCENES_PATH, arguments, false),
            ControlTool::UnityPalette => self.palette(arguments),
            ControlTool::UnityBuild => self.unity(UNITY_BUILD_PATH, arguments, false),
            ControlTool::UnityProfilerRecord => self.profiler_record(arguments),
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
        if let Some(project) = project_of(arguments) {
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
        if let Some(project) = project_of(arguments) {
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
        let frame_time_ms = number(arguments.frame_time_ms, "frame_time_ms")?;
        let gc_alloc_kb = number(arguments.gc_alloc_kb, "gc_alloc_kb")?;
        let optional = |value: Option<f64>, name: &str| {
            value.map(|value| number(Some(value), name)).transpose()
        };
        let body = ProfilerSnapshotBody {
            frame_time_ms,
            gc_alloc_kb,
            fps: optional(arguments.fps, "fps")?,
            memory_mb: optional(arguments.memory_mb, "memory_mb")?,
            draw_calls: arguments.draw_calls,
            label: arguments.label.as_deref().unwrap_or("mcp"),
            project: project_of(arguments),
        };
        self.submit(UNITY_PROFILER_SNAPSHOT_PATH, &body)
    }

    fn scriptable_table(&self, arguments: &ControlArguments) -> Result<Value, String> {
        let mut request = get(UNITY_SCRIPTABLE_TABLE_PATH);
        if let Some(project) = project_of(arguments) {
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
        let body = PatchBody {
            path: required(&arguments.path, "path")?,
            patches,
            dry_run: arguments.dry_run.unwrap_or(false),
            project: project_of(arguments),
        };
        self.submit(route, &body)
    }

    fn start_session(&self, arguments: &ControlArguments) -> Result<Value, String> {
        let cwd = required(&arguments.cwd, "cwd")?;
        let prompt = required(&arguments.prompt, "prompt")?;
        let projects = self.fetch(get(PROJECTS))?;
        let wanted = path_key(cwd);
        let project_id = projects
            .as_array()
            .and_then(|projects| {
                projects.iter().find(|project| {
                    project["path"]
                        .as_str()
                        .is_some_and(|path| path_key(path) == wanted)
                })
            })
            .and_then(|project| project["id"].as_str())
            .ok_or_else(|| format!("no registered project has the checkout {cwd}"))?;
        let body = SessionStartBody {
            project_id,
            engine: ENGINE_PROMPT,
            prompt,
            provider: arguments
                .provider
                .as_ref()
                .map(|provider| safe(provider, "provider"))
                .transpose()?,
            model: arguments
                .model
                .as_ref()
                .map(|model| safe(model, "model"))
                .transpose()?,
        };
        self.submit(SESSIONS, &body)
    }
}

/// The project a unity tool is asked about, when it names one.
fn project_of(arguments: &ControlArguments) -> Option<&str> {
    arguments.project.as_deref().filter(|p| !p.is_empty())
}

fn get(path: &str) -> ControlRequest {
    ControlRequest {
        method: ControlMethod::Get,
        path: path.to_string(),
        query: Vec::new(),
        body: None,
    }
}

fn post(path: &str, body: Value) -> ControlRequest {
    ControlRequest {
        method: ControlMethod::Post,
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
    let allowed = |character: char| is_identifier_character(character) || character == ':';
    if is_path_segment(value) && value.chars().all(allowed) && !value.contains("..") {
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

/// The first `limit` entries of a list answer: a bare array or `{ "entries": [...] }`.
fn cap_list(mut value: Value, limit: usize) -> Value {
    let list = match &mut value {
        Value::Array(list) => Some(list),
        Value::Object(map) => map.get_mut("entries").and_then(Value::as_array_mut),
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
    let mark = format!("{TRUNCATED_MARKER}{total} chars in all]");
    aidp_util::text::ellipsize(&text, MAX_TEXT_CHARS, &mark)
}

/// Runs `aidp mcp control` until stdin closes.
pub fn run(daemon_url: Option<String>) -> anyhow::Result<CommandOutput> {
    let backend = HttpBackend {
        base_url: gateway_url(daemon_url.as_deref()),
        token: ui_token(),
    };
    let server = McpControlServer { backend: &backend };
    serve(std::io::stdin().lock(), std::io::stdout().lock(), &server)?;
    Ok(CommandOutput::empty())
}

#[cfg(test)]
#[path = "../../tests/unit/mcp_control_tests.rs"]
mod tests;
