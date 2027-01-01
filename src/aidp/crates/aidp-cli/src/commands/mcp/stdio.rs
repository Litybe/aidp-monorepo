//! The stdio JSON-RPC server every `aidp mcp` command runs: one request per line.

use crate::models::constants::mcp_rag::{
    CODE_INVALID_PARAMS, CODE_INVALID_REQUEST, CODE_PARSE_ERROR, LINE_TOO_LONG, MAX_LINE_BYTES,
    METHOD_PING, NOTIFICATION_PREFIX, PROTOCOL_VERSION,
};
use crate::models::json_rpc_request::JsonRpcRequest;
use crate::models::tool_call_params::ToolCallParams;
use crate::models::tool_listing::ToolListing;
use crate::models::tool_spec::ToolSpec;
use crate::models::tools_list::ToolsList;
use aidp_agents::models::constants::json_rpc::{
    CODE_METHOD_NOT_FOUND, METHOD_INITIALIZE, METHOD_TOOLS_CALL, METHOD_TOOLS_LIST,
};
use aidp_agents::models::json_rpc_response::JsonRpcResponse;
use serde_json::{json, Value};
use std::io::{BufRead, Read, Write};

/// One stdio MCP server: answers a request line, `None` for a notification.
pub trait LineHandler {
    fn handle_line(&self, line: &str) -> Option<String>;
}

/// The tools of one MCP server and how it runs them; its `LineHandler` comes with it.
pub trait McpToolServer {
    const NAME: &'static str;
    const TOOLS: &'static [ToolSpec];
    fn call_tool(&self, id: Value, name: String, arguments: Value) -> JsonRpcResponse;
}

impl<T: McpToolServer> LineHandler for T {
    fn handle_line(&self, line: &str) -> Option<String> {
        let tools = tools_list_result(T::TOOLS);
        respond_line(line, T::NAME, &tools, &|id, params| {
            dispatch(self, id, params)
        })
    }
}

fn dispatch(server: &impl McpToolServer, id: Value, params: Value) -> JsonRpcResponse {
    match serde_json::from_value::<ToolCallParams>(params) {
        Ok(call) => server.call_tool(id, call.name, call.arguments),
        Err(error) => JsonRpcResponse::error(id, CODE_INVALID_PARAMS, error.to_string()),
    }
}

/// The `tools/list` result; a schema that is not JSON is listed as `null`.
fn tools_list_result(tools: &[ToolSpec]) -> Value {
    let tools = tools
        .iter()
        .map(|tool| ToolListing {
            name: tool.name,
            description: tool.description,
            input_schema: serde_json::from_str(tool.schema).unwrap_or(Value::Null),
        })
        .collect();
    serde_json::to_value(ToolsList { tools }).unwrap_or(Value::Null)
}

/// The JSON-RPC envelope shared by the MCP servers: parse, `initialize`, `ping`, `tools/list`, and `tools/call` through `call_tool`.
fn respond_line(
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

fn initialize_result(server_name: &str) -> Value {
    json!({
        "protocolVersion": PROTOCOL_VERSION,
        "capabilities": { "tools": {} },
        "serverInfo": { "name": server_name, "version": env!("CARGO_PKG_VERSION") },
    })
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
            let response =
                <JsonRpcResponse>::error(Value::Null, CODE_INVALID_REQUEST, LINE_TOO_LONG);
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

#[cfg(test)]
#[path = "../../../tests/unit/stdio_tests.rs"]
mod tests;
