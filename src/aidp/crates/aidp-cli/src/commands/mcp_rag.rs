//! `aidp mcp rag`: the `rag_search` and `code_graph` tools as a stdio MCP server, backed by the daemon or the local index.

use super::memory::{open_at, retriever, Opened};
use super::CommandOutput;
use crate::args::memory::ProjectArg;
use crate::ctx::Ctx;
use crate::models::code_graph_arguments::CodeGraphArguments;
use crate::models::constants::mcp_rag::*;
use crate::models::hit_view::HitView;
use crate::models::json_rpc_request::JsonRpcRequest;
use crate::models::json_rpc_response::JsonRpcResponse;
use crate::models::rag_search_arguments::RagSearchArguments;
use crate::models::rag_search_reply::RagSearchReply;
use crate::models::tool_call_params::ToolCallParams;
use aidp_memory::agent_roles::parse_domains;
use aidp_memory::code_graph;
use aidp_memory::models::constants::code_graph::{DEFAULT_DEPTH, DEFAULT_LIMIT};
use aidp_memory::models::constants::remote::{
    BEARER_PREFIX, DEFAULT_GATEWAY_URL, ENV_GATEWAY_URL, ENV_UI_TOKEN,
};
use aidp_memory::{format_skeleton, pack, GraphQuery, GraphResult, SearchQuery, Source};
use aidp_state::models::constants::paths::{DB_FILE, GATEWAY_DIR_ENV, GATEWAY_DIR_NAME};
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const AUTHORIZATION: &str = "Authorization";

/// Where the tools get their answers; an empty `GraphQuery::project` means the current one.
pub trait RagBackend {
    fn search(&self, arguments: &RagSearchArguments) -> Result<RagSearchReply, String>;
    fn graph(&self, query: &GraphQuery) -> Result<GraphResult, String>;
}

/// `GET /api/rag/search` of the running daemon.
pub struct DaemonBackend {
    base_url: String,
    token: Option<String>,
}

impl RagBackend for DaemonBackend {
    fn search(&self, arguments: &RagSearchArguments) -> Result<RagSearchReply, String> {
        decode_reply(self.search_request(arguments).call())
    }

    fn graph(&self, query: &GraphQuery) -> Result<GraphResult, String> {
        decode_reply(self.graph_request(query).call())
    }
}

impl DaemonBackend {
    fn search_request(&self, arguments: &RagSearchArguments) -> ureq::Request {
        let mut request = self
            .get(SEARCH_PATH)
            .query("q", &arguments.query)
            .query("k", &arguments.k.to_string())
            .query("budget", &arguments.budget.to_string());
        if let Some(project) = &arguments.project {
            request = request.query("project", project);
        }
        if !arguments.sources.is_empty() {
            request = request.query("source", &arguments.sources.join(","));
        }
        if let Some(path) = &arguments.path {
            request = request.query("path", path);
        }
        request
    }

    fn graph_request(&self, query: &GraphQuery) -> ureq::Request {
        let mut request = self
            .get(GRAPH_PATH)
            .query("action", query.action.as_str())
            .query("symbol", &query.symbol)
            .query("depth", &query.depth.to_string())
            .query("limit", &query.limit.to_string());
        if !query.project.is_empty() {
            request = request.query("project", &query.project);
        }
        if let Some(target) = &query.target {
            request = request.query("target", target);
        }
        request
    }

    fn get(&self, path: &str) -> ureq::Request {
        let request = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_millis(CONNECT_TIMEOUT_MS))
            .timeout_read(Duration::from_secs(READ_TIMEOUT_SECS))
            .build()
            .get(&format!("{}{path}", self.base_url));
        match &self.token {
            Some(token) => request.set(AUTHORIZATION, &format!("{BEARER_PREFIX}{token}")),
            None => request,
        }
    }
}

/// The body of a daemon answer; an HTTP error keeps the message the daemon sent.
fn decode_reply<T: serde::de::DeserializeOwned>(
    outcome: Result<ureq::Response, ureq::Error>,
) -> Result<T, String> {
    let response = outcome.map_err(|error| match error {
        ureq::Error::Status(code, response) => {
            let mut body = String::new();
            let read = response
                .into_reader()
                .take(MAX_REPLY_BYTES)
                .read_to_string(&mut body);
            match read {
                Ok(_) => format!("daemon answered {code}: {body}"),
                Err(error) => format!("daemon answered {code}: {error}"),
            }
        }
        transport => transport.to_string(),
    })?;
    let reader = response.into_reader().take(MAX_REPLY_BYTES);
    serde_json::from_reader(reader).map_err(|error| error.to_string())
}

/// The local answer only when the daemon cannot be reached: an error it answers must reach the agent.
fn daemon_or_local<T: serde::de::DeserializeOwned>(
    outcome: Result<ureq::Response, ureq::Error>,
    local: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    match outcome {
        Err(ureq::Error::Transport(error)) => {
            tracing::warn!(%error, "rag daemon did not answer, using the local index");
            local()
        }
        answered => decode_reply(answered),
    }
}

/// The state directory of the installed layout, `<root>/gateway` next to `<root>/bin/aidp`.
fn installed_state_dir(executable: &Path) -> Option<PathBuf> {
    let directory = executable.parent()?.parent()?.join(GATEWAY_DIR_NAME);
    directory.join(DB_FILE).is_file().then_some(directory)
}

/// MCP hosts drop `AIDP_GATEWAY_DIR`: without it, the daemon's directory is found from the install.
fn local_state_dir() -> anyhow::Result<PathBuf> {
    let installed = std::env::current_exe()
        .ok()
        .filter(|_| non_empty_env(GATEWAY_DIR_ENV).is_none())
        .and_then(|executable| installed_state_dir(&executable));
    installed.map_or_else(aidp_state::state_dir, Ok)
}

/// The same lexical search as `aidp rag search --lexical`, on the local index.
pub struct LocalBackend<'a> {
    ctx: &'a Ctx,
}

impl LocalBackend<'_> {
    /// The local index of `project`; holding nothing for it is a failure, never an empty answer.
    fn open(&self, project: Option<String>) -> Result<Opened, String> {
        let directory = local_state_dir().map_err(|error| error.to_string())?;
        let opened = open_at(self.ctx, &directory, &ProjectArg { project }, false)
            .map_err(|error| error.to_string())?;
        let stats = opened
            .store
            .stats(&opened.project.key)
            .map_err(|error| error.to_string())?;
        if stats.chunks == 0 {
            return Err(format!(
                "{LOCAL_INDEX_EMPTY} {} in {}",
                opened.project.key,
                directory.display()
            ));
        }
        Ok(opened)
    }
}

impl RagBackend for LocalBackend<'_> {
    fn search(&self, arguments: &RagSearchArguments) -> Result<RagSearchReply, String> {
        let opened = self.open(arguments.project.clone())?;
        let retriever = retriever(&opened, true);
        let mut request = SearchQuery::new(opened.project.key.clone(), arguments.query.clone());
        request.sources =
            Source::parse_list(&arguments.sources.join(",")).map_err(|error| error.to_string())?;
        request.path_glob = arguments.path.clone();
        request.k = arguments.k;
        request.domains = parse_domains(&[], None).map_err(|error| error.to_string())?;
        let hits = retriever
            .search(&request)
            .map_err(|error| error.to_string())?;
        Ok(RagSearchReply {
            hits: pack(hits, arguments.budget)
                .hits
                .iter()
                .map(HitView::from)
                .collect(),
            fallback: true,
        })
    }

    fn graph(&self, query: &GraphQuery) -> Result<GraphResult, String> {
        let opened =
            self.open(Some(query.project.clone()).filter(|project| !project.is_empty()))?;
        let request = GraphQuery {
            project: opened.project.key.clone(),
            ..query.clone()
        };
        code_graph::query(&opened.store, &request).map_err(|error| error.to_string())
    }
}

/// The daemon first; the local index when the daemon does not answer.
pub struct DaemonThenLocal<'a> {
    daemon: DaemonBackend,
    local: LocalBackend<'a>,
}

impl RagBackend for DaemonThenLocal<'_> {
    fn search(&self, arguments: &RagSearchArguments) -> Result<RagSearchReply, String> {
        daemon_or_local(self.daemon.search_request(arguments).call(), || {
            self.local.search(arguments)
        })
    }

    fn graph(&self, query: &GraphQuery) -> Result<GraphResult, String> {
        daemon_or_local(self.daemon.graph_request(query).call(), || {
            self.local.graph(query)
        })
    }
}

/// The JSON-RPC handling of the server, apart from its transport.
pub struct McpRagServer<'a> {
    pub backend: &'a dyn RagBackend,
    pub project: Option<String>,
}

/// One stdio MCP server: answers a request line, `None` for a notification.
pub trait LineHandler {
    fn handle_line(&self, line: &str) -> Option<String>;
}

impl LineHandler for McpRagServer<'_> {
    fn handle_line(&self, line: &str) -> Option<String> {
        respond_line(line, SERVER_NAME, &tools_list_result(), &|id, params| {
            self.call_tool(id, params)
        })
    }
}

/// The JSON-RPC envelope shared by the MCP servers: parse, `initialize`, `ping`, `tools/list`, and `tools/call` through `call_tool`.
pub fn respond_line(
    line: &str,
    server_name: &str,
    tools: &Value,
    call_tool: &dyn Fn(Value, Value) -> JsonRpcResponse,
) -> Option<String> {
    let value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(error) => {
            return encode(JsonRpcResponse::error(
                Value::Null,
                CODE_PARSE_ERROR,
                error.to_string(),
            ))
        }
    };
    let request: JsonRpcRequest = match serde_json::from_value(value) {
        Ok(request) => request,
        Err(error) => {
            return encode(JsonRpcResponse::error(
                Value::Null,
                CODE_INVALID_REQUEST,
                error.to_string(),
            ))
        }
    };
    let id = request.id?;
    encode(match request.method.as_str() {
        METHOD_INITIALIZE => JsonRpcResponse::result(id, initialize_result(server_name)),
        METHOD_PING => JsonRpcResponse::result(id, json!({})),
        METHOD_TOOLS_LIST => JsonRpcResponse::result(id, tools.clone()),
        METHOD_TOOLS_CALL => call_tool(id, request.params),
        method if method.starts_with(NOTIFICATION_PREFIX) => return None,
        method => JsonRpcResponse::error(id, CODE_METHOD_NOT_FOUND, method),
    })
}

fn encode(response: JsonRpcResponse) -> Option<String> {
    serde_json::to_string(&response).ok()
}

/// A `tools/call` result carrying one text block.
pub fn text_result(id: Value, text: String, is_error: bool) -> JsonRpcResponse {
    JsonRpcResponse::result(
        id,
        json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }),
    )
}

impl McpRagServer<'_> {
    fn call_tool(&self, id: Value, params: Value) -> JsonRpcResponse {
        let call: ToolCallParams = match serde_json::from_value(params) {
            Ok(call) => call,
            Err(error) => {
                return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, error.to_string())
            }
        };
        if call.name == GRAPH_TOOL_NAME {
            return self.call_code_graph(id, call.arguments);
        }
        if call.name != TOOL_NAME {
            return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, UNKNOWN_TOOL);
        }
        let mut arguments: RagSearchArguments = match serde_json::from_value(call.arguments) {
            Ok(arguments) => arguments,
            Err(error) => {
                return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, error.to_string())
            }
        };
        if arguments.project.is_none() {
            arguments.project = self.project.clone();
        }
        let outcome = Source::parse_list(&arguments.sources.join(","))
            .map_err(|error| error.to_string())
            .and_then(|_| self.backend.search(&arguments))
            .map(|reply| render(&reply));
        let (text, is_error) = match outcome {
            Ok(text) => (text, false),
            Err(message) => (message, true),
        };
        text_result(id, text, is_error)
    }

    fn call_code_graph(&self, id: Value, arguments: Value) -> JsonRpcResponse {
        let arguments: CodeGraphArguments = match serde_json::from_value(arguments) {
            Ok(arguments) => arguments,
            Err(error) => {
                return JsonRpcResponse::error(id, CODE_INVALID_PARAMS, error.to_string())
            }
        };
        let query = GraphQuery {
            project: arguments
                .project
                .or_else(|| self.project.clone())
                .unwrap_or_default(),
            action: arguments.action,
            symbol: arguments.symbol,
            target: arguments.target,
            depth: arguments.depth.unwrap_or(DEFAULT_DEPTH),
            limit: arguments.limit.unwrap_or(DEFAULT_LIMIT),
        };
        match self.backend.graph(&query) {
            Ok(result) => text_result(id, format_skeleton(&result), false),
            Err(message) => text_result(id, message, true),
        }
    }
}

fn initialize_result(server_name: &str) -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": server_name, "version": env!("CARGO_PKG_VERSION") },
    })
}

fn tools_list_result() -> Value {
    let tool = |name: &str, description: &str, input_schema: &str| {
        let schema: Value = serde_json::from_str(input_schema).unwrap_or(Value::Null);
        json!({ "name": name, "description": description, "inputSchema": schema })
    };
    json!({
        "tools": [
            tool(TOOL_NAME, TOOL_DESCRIPTION, TOOL_INPUT_SCHEMA),
            tool(GRAPH_TOOL_NAME, GRAPH_TOOL_DESCRIPTION, GRAPH_TOOL_INPUT_SCHEMA),
        ],
    })
}

/// The hits as compact text: a mode line, then `path:Lstart-Lend | title | source | score` and the excerpt.
fn render(reply: &RagSearchReply) -> String {
    let hybrid = reply
        .hits
        .iter()
        .any(|hit| HYBRID_VIAS.contains(&hit.via.as_str()));
    let mode = if reply.fallback {
        MODE_LEXICAL_FALLBACK
    } else if hybrid {
        MODE_HYBRID
    } else {
        MODE_LEXICAL
    };
    let mut lines = vec![format!(
        "{TOOL_NAME}: {} | {mode}",
        if reply.hits.is_empty() {
            NO_HIT.to_string()
        } else {
            format!("{} hit(s)", reply.hits.len())
        }
    )];
    for hit in &reply.hits {
        lines.push(format!(
            "\n{} | {} | {} | {:.3}\n{}",
            hit.citation,
            hit.title,
            hit.source,
            hit.score,
            hit.text.trim_end()
        ));
    }
    lines.join("\n")
}

/// Answers every line of `input` on `output` until `input` ends.
pub fn serve(
    input: impl BufRead,
    mut output: impl Write,
    server: &impl LineHandler,
) -> std::io::Result<()> {
    let mut input = input;
    let mut buffer = Vec::new();
    loop {
        buffer.clear();
        let read = input
            .by_ref()
            .take(MAX_LINE_BYTES + 1)
            .read_until(b'\n', &mut buffer)?;
        if read == 0 {
            return Ok(());
        }
        if buffer.len() as u64 > MAX_LINE_BYTES && buffer.last() != Some(&b'\n') {
            skip_line(&mut input)?;
            let response = JsonRpcResponse::error(Value::Null, CODE_INVALID_REQUEST, LINE_TOO_LONG);
            if let Ok(text) = serde_json::to_string(&response) {
                writeln!(output, "{text}")?;
                output.flush()?;
            }
            continue;
        }
        let line = String::from_utf8(std::mem::take(&mut buffer))
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        if line.trim().is_empty() {
            continue;
        }
        if let Some(response) = server.handle_line(&line) {
            writeln!(output, "{response}")?;
            output.flush()?;
        }
    }
}

fn skip_line(input: &mut impl BufRead) -> std::io::Result<()> {
    loop {
        let chunk = input.fill_buf()?;
        if chunk.is_empty() {
            return Ok(());
        }
        match chunk.iter().position(|byte| *byte == b'\n') {
            Some(index) => {
                input.consume(index + 1);
                return Ok(());
            }
            None => {
                let len = chunk.len();
                input.consume(len);
            }
        }
    }
}

pub fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

/// The daemon base URL: the flag, then `AIDP_GATEWAY_URL`, then the local default.
pub fn daemon_base_url(daemon_url: Option<String>) -> String {
    daemon_url
        .filter(|url| !url.is_empty())
        .or_else(|| non_empty_env(ENV_GATEWAY_URL))
        .unwrap_or_else(|| DEFAULT_GATEWAY_URL.to_string())
        .trim_end_matches('/')
        .to_string()
}

/// Runs `aidp mcp rag` until stdin closes.
pub fn run(
    ctx: &Ctx,
    project: Option<String>,
    daemon_url: Option<String>,
) -> anyhow::Result<CommandOutput> {
    let base_url = daemon_base_url(daemon_url);
    let backend = DaemonThenLocal {
        daemon: DaemonBackend {
            base_url,
            token: non_empty_env(ENV_UI_TOKEN),
        },
        local: LocalBackend { ctx },
    };
    let server = McpRagServer {
        backend: &backend,
        project: project.filter(|project| !project.is_empty()),
    };
    serve(std::io::stdin().lock(), std::io::stdout().lock(), &server)?;
    Ok(CommandOutput::empty())
}

#[cfg(test)]
#[path = "../../tests/unit/mcp_rag_tests.rs"]
mod tests;
