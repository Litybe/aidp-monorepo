//! One connection to an upstream MCP server, over stdio or streamable HTTP.

use crate::models::constants::mcp_hub::*;
use crate::models::enums::mcp_upstream_error::McpUpstreamError;
use crate::models::mcp_message::McpMessage;
use aidp_agents::models::constants::json_rpc::CODE_METHOD_NOT_FOUND;
use aidp_agents::models::constants::json_rpc::JSON_RPC_VERSION;
use aidp_agents::models::json_rpc_error::JsonRpcError;
use aidp_agents::{McpServerConfig, McpTransport};
use aidp_core::{
    models::process::ProcessSpec,
    process_runner::{ProcessRunner, SpawnedChild},
};
use aidp_util::http::APPLICATION_JSON;
use aidp_util::http::CONTENT_TYPE;
use aidp_util::http::EVENT_STREAM;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub trait McpUpstream {
    fn request(
        &mut self,
        method: &str,
        params: Value,
        limit: Duration,
    ) -> Result<Value, McpUpstreamError>;

    fn notify(&mut self, method: &str) -> Result<(), McpUpstreamError>;
}

pub trait McpConnector {
    fn connect(&self, config: &McpServerConfig) -> Result<Box<dyn McpUpstream>, McpUpstreamError>;
}

/// The real connector: spawns stdio servers through `runner`, reaches HTTP ones with `ureq`.
pub struct SystemConnector<'a> {
    pub runner: &'a dyn ProcessRunner,
}

impl McpConnector for SystemConnector<'_> {
    fn connect(&self, config: &McpServerConfig) -> Result<Box<dyn McpUpstream>, McpUpstreamError> {
        match config.transport {
            McpTransport::Stdio => Ok(Box::new(StdioUpstream::spawn(self.runner, config)?)),
            McpTransport::Http => Ok(Box::new(HttpUpstream::new(config)?)),
        }
    }
}

fn transport(message: impl Into<String>) -> McpUpstreamError {
    McpUpstreamError::Transport(message.into())
}

fn outgoing(id: Option<u64>, method: &str, params: Option<Value>) -> McpMessage {
    McpMessage {
        jsonrpc: JSON_RPC_VERSION.to_string(),
        id: id.map(Value::from),
        method: Some(method.to_string()),
        params,
        ..McpMessage::default()
    }
}

fn encode(message: &McpMessage) -> Result<String, McpUpstreamError> {
    serde_json::to_string(message).map_err(|_| transport(INVALID_REPLY))
}

/// The outcome carried by `message` when it answers request `id`.
fn answer(message: McpMessage, id: u64) -> Option<Result<Value, McpUpstreamError>> {
    if message.method.is_some() || message.id != Some(Value::from(id)) {
        return None;
    }
    Some(match message.error {
        Some(error) => Err(McpUpstreamError::Rpc(error.message)),
        None => Ok(message.result.unwrap_or(Value::Null)),
    })
}

/// One line of at most [`MAX_MESSAGE_BYTES`]; `None` at the end of the stream.
fn read_message_line(input: &mut impl BufRead) -> Result<Option<String>, McpUpstreamError> {
    let mut line = Vec::new();
    let read = input
        .take(MAX_MESSAGE_BYTES + 1)
        .read_until(b'\n', &mut line)
        .map_err(|_| transport(CLOSED))?;
    if read as u64 > MAX_MESSAGE_BYTES {
        return Err(transport(TOO_LONG));
    }
    Ok((read > 0).then(|| String::from_utf8_lossy(&line).into_owned()))
}

pub struct StdioUpstream {
    child: Option<Box<dyn SpawnedChild>>,
    input: Box<dyn Write + Send>,
    lines: Receiver<Result<String, McpUpstreamError>>,
    next_id: u64,
}

impl StdioUpstream {
    fn spawn(
        runner: &dyn ProcessRunner,
        config: &McpServerConfig,
    ) -> Result<Self, McpUpstreamError> {
        let command = config.command.clone().unwrap_or_default();
        let mut spec = ProcessSpec::new(command).args(config.args.clone());
        spec.envs = config.env.clone();
        spec.piped_stdin = true;
        spec.piped_stdout = true;
        spec.piped_stderr = true;
        spec.owned_process_group = true;
        spec.pinned_program = true;
        let mut child = runner
            .spawn(&spec)
            .map_err(|error| transport(format!("{LAUNCH_FAILED}: {}", error.kind())))?;
        if let Some(mut stderr) = child.take_stderr() {
            std::thread::spawn(move || std::io::copy(&mut stderr, &mut std::io::sink()));
        }
        let (Some(input), Some(output)) = (child.take_stdin(), child.take_stdout()) else {
            let _ = child.kill_tree();
            return Err(transport(LAUNCH_FAILED));
        };
        let mut upstream = Self::over(input, output);
        upstream.child = Some(child);
        Ok(upstream)
    }

    /// Speaks over already opened streams.
    pub fn over(input: Box<dyn Write + Send>, output: Box<dyn Read + Send>) -> Self {
        let (sender, lines) = channel();
        std::thread::spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                let line = match read_message_line(&mut output) {
                    Ok(Some(line)) => Ok(line),
                    Ok(None) => return,
                    Err(error) => Err(error),
                };
                let failed = line.is_err();
                if sender.send(line).is_err() || failed {
                    return;
                }
            }
        });
        Self {
            child: None,
            input,
            lines,
            next_id: 0,
        }
    }

    fn send(&mut self, message: &McpMessage) -> Result<(), McpUpstreamError> {
        let line = encode(message)?;
        writeln!(self.input, "{line}")
            .and_then(|()| self.input.flush())
            .map_err(|_| transport(CLOSED))
    }

    fn refuse(&mut self, id: Value) -> Result<(), McpUpstreamError> {
        self.send(&McpMessage {
            jsonrpc: JSON_RPC_VERSION.to_string(),
            id: Some(id),
            error: Some(JsonRpcError {
                code: CODE_METHOD_NOT_FOUND.into(),
                message: "unsupported by the hub".to_string(),
            }),
            ..McpMessage::default()
        })
    }
}

impl McpUpstream for StdioUpstream {
    fn request(
        &mut self,
        method: &str,
        params: Value,
        limit: Duration,
    ) -> Result<Value, McpUpstreamError> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&outgoing(Some(id), method, Some(params)))?;
        let deadline = Instant::now() + limit;
        loop {
            let line = match self
                .lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(line) => line?,
                Err(RecvTimeoutError::Timeout) => return Err(transport("no reply in time")),
                Err(RecvTimeoutError::Disconnected) => return Err(transport(CLOSED)),
            };
            let Ok(message) = serde_json::from_str::<McpMessage>(&line) else {
                continue;
            };
            match (&message.method, message.id.clone()) {
                (Some(_), Some(server_id)) => self.refuse(server_id)?,
                _ => {
                    if let Some(outcome) = answer(message, id) {
                        return outcome;
                    }
                }
            }
        }
    }

    fn notify(&mut self, method: &str) -> Result<(), McpUpstreamError> {
        self.send(&outgoing(None, method, None))
    }
}

impl Drop for StdioUpstream {
    fn drop(&mut self) {
        let Some(child) = &mut self.child else {
            return;
        };
        if child.kill_tree().is_err() {
            let _ = child.kill();
        }
        let deadline = Instant::now() + REAP_TIMEOUT;
        while matches!(child.try_wait(), Ok(None)) && Instant::now() < deadline {
            std::thread::sleep(REAP_POLL);
        }
    }
}

struct HttpUpstream {
    agent: ureq::Agent,
    url: String,
    headers: std::collections::BTreeMap<String, String>,
    session: Option<String>,
    next_id: u64,
}

impl HttpUpstream {
    fn new(config: &McpServerConfig) -> Result<Self, McpUpstreamError> {
        let url = config
            .url
            .clone()
            .ok_or_else(|| transport(INCOMPLETE_DEFINITION))?;
        Ok(Self {
            agent: ureq::AgentBuilder::new()
                .timeout_connect(CONNECT_TIMEOUT)
                .redirects(0)
                .build(),
            url,
            headers: config.headers.clone(),
            session: None,
            next_id: 0,
        })
    }

    fn post(
        &mut self,
        message: &McpMessage,
        limit: Duration,
    ) -> Result<ureq::Response, McpUpstreamError> {
        let mut request = self
            .agent
            .post(&self.url)
            .timeout(limit)
            .set("Accept", ACCEPT_BOTH)
            .set(CONTENT_TYPE, APPLICATION_JSON);
        for (name, value) in &self.headers {
            request = request.set(name, value);
        }
        if let Some(session) = &self.session {
            request = request.set(HEADER_SESSION, session);
        }
        let response = request
            .send_string(&encode(message)?)
            .map_err(|error| match error {
                ureq::Error::Status(status, _) => transport(format!("HTTP status {status}")),
                ureq::Error::Transport(_) => transport("server unreachable"),
            })?;
        if let Some(session) = response.header(HEADER_SESSION) {
            self.session = Some(session.to_string());
        }
        Ok(response)
    }
}

/// The reply to request `id` in an event stream, read until it shows up.
fn event_stream_answer(mut input: impl BufRead, id: u64) -> Result<Value, McpUpstreamError> {
    let mut data = String::new();
    loop {
        let line = read_message_line(&mut input)?;
        let text = line.as_deref().unwrap_or_default().trim_end();
        if let Some(part) = text.strip_prefix(SSE_DATA_PREFIX) {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(part.strip_prefix(' ').unwrap_or(part));
            if data.len() as u64 > MAX_MESSAGE_BYTES {
                return Err(transport(TOO_LONG));
            }
        } else if text.is_empty() {
            if let Some(outcome) = serde_json::from_str(&data)
                .ok()
                .and_then(|message| answer(message, id))
            {
                return outcome;
            }
            data.clear();
        }
        if line.is_none() {
            return Err(transport(CLOSED));
        }
    }
}

fn json_answer(input: impl Read, id: u64) -> Result<Value, McpUpstreamError> {
    let mut body = Vec::new();
    input
        .take(MAX_MESSAGE_BYTES)
        .read_to_end(&mut body)
        .map_err(|_| transport(CLOSED))?;
    serde_json::from_slice(&body)
        .ok()
        .and_then(|message| answer(message, id))
        .unwrap_or_else(|| Err(transport(INVALID_REPLY)))
}

impl McpUpstream for HttpUpstream {
    fn request(
        &mut self,
        method: &str,
        params: Value,
        limit: Duration,
    ) -> Result<Value, McpUpstreamError> {
        self.next_id += 1;
        let id = self.next_id;
        let response = self.post(&outgoing(Some(id), method, Some(params)), limit)?;
        if response.content_type() == EVENT_STREAM {
            event_stream_answer(BufReader::new(response.into_reader()), id)
        } else {
            json_answer(response.into_reader(), id)
        }
    }

    fn notify(&mut self, method: &str) -> Result<(), McpUpstreamError> {
        self.post(&outgoing(None, method, None), HANDSHAKE_TIMEOUT)
            .map(|_| ())
    }
}

#[cfg(test)]
#[path = "../tests/unit/mcp_upstream_tests.rs"]
mod tests;
