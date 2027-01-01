//! One `hermes acp` process per session: JSON-RPC over stdio, a reader thread and a pump thread.
//! Startup is synchronous; the pump answers the viewer's requests and forwards the translated events.

use aidp_agents::models::constants::json_rpc::CODE_METHOD_NOT_FOUND;
use aidp_agents::models::constants::json_rpc::METHOD_INITIALIZE;
use aidp_agents::models::enums::turn_subtype::TurnSubtype;
use aidp_agents::models::json_rpc_response::JsonRpcResponse;
use std::collections::BTreeMap;
use std::io::Write;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use aidp_agents::models::constants::child_process::NO_STDOUT_MESSAGE;
use aidp_agents::models::constants::mcp::HUB_SERVER_NAME;
use aidp_agents::redact::{redact_event, redact_text};
use aidp_agents::{
    models::{
        agent_handle::AgentHandle,
        agent_spec::AgentSpec,
        enums::{agent_error::AgentError, permission_mode::PermissionMode},
        mcp_configuration::McpConfiguration,
        token_usage::TokenUsage,
    },
    AgentAnswer, AgentControl, AgentEvent, AgentImage, ExitReason, McpServerConfig, McpTransport,
};
use aidp_provider_stdio::launch::{first_persona, process_spec, prompt, with_denied_mcp_note};
use aidp_provider_stdio::models::constants::child_process::{EXIT_GRACE, INTERRUPTED_RESULT};
use aidp_provider_stdio::streams::{
    closed_input, collect_stderr_lines, join_within, read_lines, read_until_end,
};
use aidp_provider_stdio::turn_events::with_detail;
use aidp_provider_stdio::ExitSignal;
use aidp_util::sync::{lock, recover, try_lock};
use serde::Serialize;
use serde_json::Value;

use crate::hermes_acp_events::{
    model_of, resolve_model, review_events, strip_provider, turn_ended,
};
use crate::hermes_config::{mcp_variables, read_config};
use crate::lenient::read;
use crate::models::acp_env_variable::AcpEnvVariable;
use crate::models::acp_mcp_server::AcpMcpServer;
use crate::models::acp_session_result::AcpSessionResult;
use crate::models::constants::hermes_acp::{
    ACP_COMMAND, ACP_HTTP_TRANSPORT, AUTO_MODEL, CANCEL_EXIT_WAIT, CANCEL_REPLY_WAIT, CHILD_POLL,
    CONFIG_EDIT_POLICY, CONFIG_EFFORT, EDIT_POLICY_SESSION, METHOD_CANCEL,
    METHOD_NOT_FOUND_MESSAGE, METHOD_SESSION_LOAD, METHOD_SESSION_NEW, METHOD_SESSION_PROMPT,
    METHOD_SET_CONFIG, MODEL_OPTION_ID, REVIEW_ID_PREFIX, YOLO_ENV, YOLO_ENV_VALUE,
};
use crate::models::constants::hermes_cost::COST_READ_FAILED_MESSAGE;
use crate::models::constants::hermes_launch::{CLOSE_GRACE, HERMES_EFFORTS};
use crate::models::constants::hermes_messages::{
    ACP_EXITED_MESSAGE, ACP_NO_SESSION_MESSAGE, ACP_REQUEST_FAILED_PREFIX,
    ACP_UNKNOWN_QUESTION_MESSAGE, EXIT_MESSAGE_PREFIX, IMAGES_UNSUPPORTED_MESSAGE,
    INACTIVITY_MESSAGE, NO_EXIT_CODE_MESSAGE, STARTUP_SILENCE_MESSAGE, STDERR_LOG_MESSAGE,
    TURN_RUNNING_MESSAGE, UNLISTED_CHOICE_MESSAGE,
};
use crate::models::enums::{AcpAgentRequest, AcpPromptBlock};
use crate::models::{
    AcpCancelParams, AcpConfigParams, AcpInitializeParams, AcpLoadSessionParams,
    AcpNewSessionParams, AcpNotification, AcpPromptParams, AcpRequest, HermesAcpControl,
    HermesAcpPumpGuard, HermesAcpSession, HermesAcpState, HermesProvider,
};

/// The MCP servers the host gave the session, as ACP `mcpServers`.
fn hub_servers(spec: &AgentSpec) -> Result<Vec<AcpMcpServer>, AgentError> {
    let Some(configuration) = &spec.mcp_hub else {
        return Ok(Vec::new());
    };
    let shared = mcp_variables(&read_config().unwrap_or_default(), &|name| {
        std::env::var(name).ok().filter(|value| !value.is_empty())
    });
    acp_servers(configuration, &shared)
}

fn required<'a>(
    value: Option<&'a str>,
    server: &McpServerConfig,
    field: &str,
) -> Result<&'a str, AgentError> {
    value
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AgentError::Config(format!("MCP server `{}` has no {field}", server.name)))
}

/// `shared` goes to the hub alone: a server plugged in directly only gets its own variables.
fn acp_servers(
    configuration: &McpConfiguration,
    shared: &BTreeMap<String, String>,
) -> Result<Vec<AcpMcpServer>, AgentError> {
    let expand = |value: &str| configuration.expand(value);
    let variables = |values: &BTreeMap<String, String>| {
        values
            .iter()
            .map(|(name, value)| {
                Ok(AcpEnvVariable {
                    name: name.clone(),
                    value: expand(value)?,
                })
            })
            .collect::<Result<Vec<_>, AgentError>>()
    };
    configuration
        .servers
        .iter()
        .map(|server| {
            if server.transport == McpTransport::Http {
                return Ok(AcpMcpServer {
                    transport: Some(ACP_HTTP_TRANSPORT),
                    name: server.name.clone(),
                    command: None,
                    args: None,
                    env: None,
                    url: Some(expand(required(server.url.as_deref(), server, "url")?)?),
                    headers: Some(variables(&server.headers)?),
                });
            }
            let mut env = variables(&server.env)?;
            if server.name == HUB_SERVER_NAME {
                env.extend(
                    shared
                        .iter()
                        .filter(|(name, _)| !server.env.contains_key(*name))
                        .map(|(name, value)| AcpEnvVariable {
                            name: name.clone(),
                            value: value.clone(),
                        }),
                );
            }
            Ok(AcpMcpServer {
                transport: None,
                name: server.name.clone(),
                command: Some(expand(required(
                    server.command.as_deref(),
                    server,
                    "command",
                )?)?),
                args: Some(
                    server
                        .args
                        .iter()
                        .map(|arg| expand(arg))
                        .collect::<Result<_, _>>()?,
                ),
                env: Some(env),
                url: None,
                headers: None,
            })
        })
        .collect()
}

/// Allocates the id of a request and records it, under the caller's lock.
fn register<P: Serialize>(
    state: &mut HermesAcpState,
    method: &'static str,
    params: P,
) -> Result<(u64, Value), AgentError> {
    state.next_id += 1;
    let id = state.next_id;
    let frame = to_frame(&AcpRequest::new(id, method, params))?;
    state.translator.observe_outgoing(&frame);
    Ok((id, frame))
}

fn to_frame<T: Serialize>(frame: &T) -> Result<Value, AgentError> {
    Ok(serde_json::to_value(frame).map_err(std::io::Error::from)?)
}

/// Starts the session on `hermes acp`: spawns it and returns; the session opens in the background.
pub(crate) fn start_acp(
    provider: &HermesProvider,
    spec: AgentSpec,
    program: PathBuf,
    mut env: BTreeMap<String, String>,
    secrets: Vec<String>,
) -> Result<AgentHandle, AgentError> {
    let ask_permissions = !spec.headless
        && !matches!(
            spec.permission_mode,
            PermissionMode::Bypass | PermissionMode::DontAsk
        );
    if !ask_permissions {
        env.insert(YOLO_ENV.to_string(), YOLO_ENV_VALUE.to_string());
    }
    let process = process_spec(
        &program,
        vec![ACP_COMMAND.to_string()],
        &spec.work_dir,
        &env,
        &spec.env_remove,
    );
    let mut child = provider.runner.spawn(&process)?;
    let (events, receiver) = mpsc::channel();
    let review_events_out = events.clone();
    let review_secrets = secrets.clone();
    let mut review_count = 0u32;
    let stderr = child.take_stderr().map(|stderr| {
        collect_stderr_lines(stderr, secrets.clone(), STDERR_LOG_MESSAGE, move |line| {
            review_count += 1;
            let id = format!("{REVIEW_ID_PREFIX}{review_count}");
            for event in review_events(line, &id) {
                let _ = review_events_out.send(redact_event(&review_secrets, event));
            }
        })
    });
    let (Some(stdout), Some(stdin)) = (child.take_stdout(), child.take_stdin()) else {
        let _ = child.kill();
        return Err(AgentError::Spawn(NO_STDOUT_MESSAGE.to_string()));
    };
    let session = Arc::new(HermesAcpSession {
        spec,
        events,
        writer: Mutex::new(Some(stdin)),
        child: Mutex::new(Some(child)),
        state: Mutex::new(HermesAcpState::new()),
        changed: Condvar::new(),
        exit: ExitSignal::default(),
        secrets,
        state_db: crate::hermes_cost::state_db_path(|name| {
            env.get(name).cloned().or_else(|| std::env::var(name).ok())
        }),
        prices: provider.entry.prices.clone(),
        billed: Mutex::default(),
        loaded_cost: Mutex::default(),
        startup_timeout: provider.startup_timeout,
        inactivity_timeout: provider.inactivity_timeout,
    });
    lock(&session.state).translator.ask_permissions = ask_permissions;
    let (sender, lines) = mpsc::channel();
    read_lines(stdout, sender);
    let pumped = session.clone();
    thread::spawn(move || pump(&pumped, &lines, stderr));
    let handshaken = session.clone();
    let fixed_args = provider.entry.args.clone();
    thread::spawn(move || handshaken.handshake(&fixed_args));
    Ok(AgentHandle::new(
        receiver,
        Box::new(HermesAcpControl { session }),
    ))
}

impl HermesAcpSession {
    /// Gives a turn the tokens it added to the session tree and what the tree cost since this process started.
    fn price_turn(&self, event: &mut AgentEvent, session_id: Option<&str>) {
        let AgentEvent::TurnEnded {
            cost_usd, usage, ..
        } = event
        else {
            return;
        };
        let Some((total, total_cost)) = self.tree_cost(session_id) else {
            return;
        };
        let mut billed = lock(&self.billed);
        let before = std::mem::replace(&mut *billed, total);
        *usage = Some(TokenUsage {
            input: total.input.saturating_sub(before.input),
            output: total.output.saturating_sub(before.output),
            cache_creation: total.cache_creation.saturating_sub(before.cache_creation),
            cache_read: total.cache_read.saturating_sub(before.cache_read),
        });
        *cost_usd = Some((total_cost - *lock(&self.loaded_cost)).max(0.0));
    }

    fn tree_cost(&self, session_id: Option<&str>) -> Option<(TokenUsage, f64)> {
        let (session_id, database) = (session_id?, self.state_db.as_deref()?);
        crate::hermes_cost::session_tree_cost(database, session_id, &self.prices).unwrap_or_else(
            |error| {
                tracing::warn!(%error, "{COST_READ_FAILED_MESSAGE}");
                None
            },
        )
    }

    /// A resumed session starts from what its tree already spent, which earlier processes reported.
    fn skip_loaded_history(&self) {
        if let Some((total, total_cost)) = self.tree_cost(Some(&self.session_id())) {
            *lock(&self.billed) = total;
            *lock(&self.loaded_cost) = total_cost;
        }
    }

    /// The end of a turn Hermes never answered, priced with what it spent until then.
    fn cut_turn(&self, is_error: bool, subtype: &str, result: String) -> AgentEvent {
        let mut event = turn_ended(is_error, subtype, result, None);
        self.price_turn(&mut event, Some(&self.session_id()));
        event
    }

    fn forward(&self, event: AgentEvent) {
        let _ = self.events.send(redact_event(&self.secrets, event));
    }

    fn kill_child(&self) {
        if let Some(child) = lock(&self.child).as_mut() {
            let _ = child.kill_tree();
        }
    }

    fn child_exited(&self) -> bool {
        lock(&self.child)
            .as_mut()
            .is_none_or(|child| matches!(child.try_wait(), Ok(Some(_)) | Err(_)))
    }

    fn write_frame(&self, frame: &Value) -> Result<(), AgentError> {
        let mut line = frame.to_string();
        line.push('\n');
        let mut guard = lock(&self.writer);
        let writer = guard.as_mut().ok_or_else(closed_input)?;
        writer.write_all(line.as_bytes())?;
        Ok(writer.flush()?)
    }

    fn try_write_frame(&self, frame: &Value) -> Result<(), AgentError> {
        let mut line = frame.to_string();
        line.push('\n');
        let mut guard = try_lock(&self.writer)
            .ok_or_else(|| AgentError::Io(std::io::Error::from(std::io::ErrorKind::WouldBlock)))?;
        let writer = guard.as_mut().ok_or_else(closed_input)?;
        writer.write_all(line.as_bytes())?;
        Ok(writer.flush()?)
    }

    /// Closes stdin without waiting for a busy writer; false when it could not.
    fn try_close_writer(&self) -> bool {
        try_lock(&self.writer)
            .map(|mut guard| *guard = None)
            .is_some()
    }

    /// Closes stdin and arms the exit deadline; a writer that stays busy gets the process killed.
    fn close_and_arm(&self) {
        if self.try_close_writer() {
            lock(&self.state).close_deadline = Some(Instant::now() + CLOSE_GRACE);
        } else {
            self.kill_child();
        }
    }

    fn check_close_deadline(&self) {
        let due = {
            let mut state = lock(&self.state);
            match state.close_deadline {
                Some(deadline) if Instant::now() >= deadline => {
                    state.close_deadline = None;
                    state.grace_killed = true;
                    true
                }
                _ => false,
            }
        };
        if due && !self.child_exited() {
            self.kill_child();
        }
    }

    fn session_id(&self) -> String {
        lock(&self.state)
            .translator
            .session_id()
            .unwrap_or_default()
            .to_string()
    }

    fn send_request<P: Serialize>(
        &self,
        method: &'static str,
        params: P,
    ) -> Result<u64, AgentError> {
        let (id, frame) = register(&mut lock(&self.state), method, params)?;
        self.transmit(id, &frame)
    }

    /// Writes a registered request; a failed write forgets it.
    fn transmit(&self, id: u64, frame: &Value) -> Result<u64, AgentError> {
        if let Err(error) = self.write_frame(frame) {
            lock(&self.state).translator.forget(id);
            return Err(error);
        }
        Ok(id)
    }

    fn cancel_frame(&self) -> Result<Value, AgentError> {
        let params = AcpCancelParams {
            session_id: self.session_id(),
        };
        to_frame(&AcpNotification::new(METHOD_CANCEL, params))
    }

    /// Sends a request and waits for its reply until `deadline`; an error reply is an error.
    fn call<P: Serialize>(
        &self,
        method: &'static str,
        params: P,
        deadline: Instant,
    ) -> Result<Value, AgentError> {
        let id = self.send_request(method, params)?;
        let (mut state, _) = recover(self.changed.wait_timeout_while(
            lock(&self.state),
            deadline.saturating_duration_since(Instant::now()),
            |state| !state.replies.contains_key(&id) && !state.ended,
        ));
        let ended = state.ended;
        let reply = state.replies.remove(&id);
        drop(state);
        let frame = reply.ok_or_else(|| {
            AgentError::Spawn(
                if ended {
                    ACP_EXITED_MESSAGE
                } else {
                    STARTUP_SILENCE_MESSAGE
                }
                .to_string(),
            )
        })?;
        match crate::hermes_acp_events::error_text(&frame) {
            Some(text) => Err(AgentError::Spawn(format!(
                "{ACP_REQUEST_FAILED_PREFIX}{method}: {}",
                redact_text(&self.secrets, &text)
            ))),
            None => Ok(frame),
        }
    }

    fn set_config(
        &self,
        config_id: &'static str,
        value: String,
        deadline: Instant,
    ) -> Result<Value, AgentError> {
        let params = AcpConfigParams {
            session_id: self.session_id(),
            config_id,
            value,
        };
        self.call(METHOD_SET_CONFIG, params, deadline)
    }

    /// Runs the handshake, then releases the messages queued meanwhile; a failure ends the session.
    fn handshake(&self, fixed_args: &[String]) {
        match self.open(fixed_args) {
            Ok(()) => self.finish_handshake(),
            Err(error) => self.fail_handshake(&error),
        }
    }

    fn finish_handshake(&self) {
        let queued = {
            let mut state = lock(&self.state);
            state.ready = true;
            if let Some(event) = Self::take_drift(&mut state) {
                drop(state);
                self.forward(event);
                self.kill_child();
                return;
            }
            let has_images = state.queued.as_ref().is_some_and(|blocks| {
                blocks
                    .iter()
                    .any(|block| matches!(block, AcpPromptBlock::Image { .. }))
            });
            if !state.image_prompts && has_images {
                drop(state);
                self.fail_handshake(&AgentError::Config(IMAGES_UNSUPPORTED_MESSAGE.to_string()));
                return;
            }
            state.queued.take().map(|prompt| {
                let params = AcpPromptParams {
                    session_id: state
                        .translator
                        .session_id()
                        .unwrap_or_default()
                        .to_string(),
                    prompt,
                };
                state.last_frame = Instant::now();
                register(&mut state, METHOD_SESSION_PROMPT, params)
            })
        };
        if let Some(sent) = queued {
            let sent = sent.and_then(|(id, frame)| self.transmit(id, &frame));
            if let Err(error) = sent {
                self.fail_handshake(&error);
                return;
            }
        }
        let close_now = {
            let state = lock(&self.state);
            state.closing && !state.translator.prompt_in_flight()
        };
        if close_now {
            self.close_and_arm();
        }
    }

    fn fail_handshake(&self, error: &AgentError) {
        {
            let mut state = lock(&self.state);
            if state.cancelled || state.failed || state.ended {
                drop(state);
                self.kill_child();
                return;
            }
            state.failed = true;
            state.queued = None;
        }
        let message = match error {
            AgentError::Spawn(message) => message.clone(),
            other => other.config_message().unwrap_or_else(|| other.to_string()),
        };
        self.report_start_failure(message);
        self.kill_child();
    }

    fn report_start_failure(&self, message: String) {
        let message = redact_text(&self.secrets, &message);
        self.forward(AgentEvent::Log {
            line: message.clone(),
        });
        self.forward(turn_ended(true, TurnSubtype::Error.as_str(), message, None));
    }

    fn open(&self, fixed_args: &[String]) -> Result<(), AgentError> {
        let cwd = self.spec.work_dir.to_string_lossy().into_owned();
        let deadline = Instant::now() + self.startup_timeout;
        let initialized = self.call(METHOD_INITIALIZE, AcpInitializeParams::aidp(), deadline)?;
        lock(&self.state).image_prompts = initialized
            .pointer("/result/agentCapabilities/promptCapabilities/image")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        match self
            .spec
            .resume_session_id
            .as_deref()
            .filter(|id| !id.is_empty())
        {
            Some(id) => self.call(
                METHOD_SESSION_LOAD,
                AcpLoadSessionParams {
                    cwd,
                    session_id: id.to_string(),
                    mcp_servers: hub_servers(&self.spec)?,
                },
                deadline,
            )?,
            None => self.call(
                METHOD_SESSION_NEW,
                AcpNewSessionParams {
                    cwd,
                    mcp_servers: hub_servers(&self.spec)?,
                },
                deadline,
            )?,
        };
        {
            let state = lock(&self.state);
            if state.translator.session_id().is_none() {
                return Err(AgentError::Spawn(ACP_NO_SESSION_MESSAGE.to_string()));
            }
        }
        if self
            .spec
            .resume_session_id
            .as_deref()
            .is_some_and(|id| !id.is_empty())
        {
            self.skip_loaded_history();
        }
        let mut effort = self.spec.effort.clone().filter(|effort| !effort.is_empty());
        if let Some(requested) = self
            .spec
            .model
            .as_deref()
            .filter(|model| !model.is_empty() && *model != AUTO_MODEL)
        {
            let suffix_effort = self.select_model(requested, fixed_args, deadline)?;
            effort = effort.or(suffix_effort);
        }
        if let Some(effort) = effort {
            self.set_config(CONFIG_EFFORT, effort, deadline)?;
        }
        self.set_config(
            CONFIG_EDIT_POLICY,
            EDIT_POLICY_SESSION.to_string(),
            deadline,
        )?;
        self.release_start();
        Ok(())
    }

    /// Reports the session start once its model is final, before any later event.
    fn release_start(&self) {
        let mut state = lock(&self.state);
        state.handshaking = false;
        let model = state.translator.model().map(str::to_string);
        if let Some(mut event) = state.held_start.take() {
            if let AgentEvent::SessionStarted { model: slot, .. } = &mut event {
                slot.clone_from(&model);
            }
            self.forward(event);
        }
    }

    /// Selects `requested` and refuses the start when Hermes reports another model; returns the
    /// effort the requested name carries, if any.
    fn select_model(
        &self,
        requested: &str,
        fixed_args: &[String],
        deadline: Instant,
    ) -> Result<Option<String>, AgentError> {
        let choices = lock(&self.state).translator.model_choices().to_vec();
        let (provider, bare_request) = crate::hermes_launch::split_provider_model(requested)
            .map_or_else(
                || (crate::hermes_usage::provider_flag(fixed_args), requested),
                |(provider, bare)| (Some(provider), bare),
            );
        let resolution = resolve_model(&choices, provider, bare_request, &HERMES_EFFORTS);
        let reply = self.set_config(MODEL_OPTION_ID, resolution.value.clone(), deadline)?;
        let actual = model_of(&read::<AcpSessionResult>(&reply["result"]).config_options)
            .or_else(|| lock(&self.state).translator.model().map(str::to_string));
        let accepted = vec![strip_provider(&resolution.value), resolution.bare];
        if actual
            .as_ref()
            .is_some_and(|actual| accepted.contains(actual))
        {
            let mut state = lock(&self.state);
            state.requested_model = Some(requested.to_string());
            state.accepted_models = accepted;
            return Ok(resolution.effort);
        }
        Err(AgentError::InvalidReply(format!(
            "Hermes runs the model `{}` instead of the requested `{requested}`: the provider or model is unknown to it",
            actual.unwrap_or_default()
        )))
    }

    /// The error turn that ends the session when Hermes runs another model than the one set.
    fn take_drift(state: &mut HermesAcpState) -> Option<AgentEvent> {
        let requested = state.requested_model.clone()?;
        let actual = state.translator.model()?.to_string();
        if !state.ready || state.failed || state.accepted_models.contains(&actual) {
            return None;
        }
        state.failed = true;
        state.queued = None;
        state.translator.abandon_prompt();
        let message = format!("Hermes replaced model {requested} with {actual}");
        Some(turn_ended(true, TurnSubtype::Error.as_str(), message, None))
    }

    fn handle_line(&self, bytes: &[u8]) {
        let line = String::from_utf8_lossy(bytes);
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        match serde_json::from_str::<Value>(trimmed) {
            Ok(frame) => self.handle_frame(&frame),
            Err(_) => self.forward(AgentEvent::Log {
                line: trimmed.to_string(),
            }),
        }
    }

    fn handle_frame(&self, frame: &Value) {
        let mut drifted = false;
        let (requests, close_now) = {
            let mut state = lock(&self.state);
            state.last_frame = Instant::now();
            if let (Some(id), None) = (frame["id"].as_u64(), frame.get("method")) {
                let waited = state
                    .translator
                    .pending_methods
                    .get(&id)
                    .is_some_and(|method| method != METHOD_SESSION_PROMPT);
                if waited {
                    state.replies.insert(id, frame.clone());
                }
            }
            let mut events = state.translator.translate_incoming(frame);
            let session_id = state.translator.session_id().map(str::to_string);
            if state.handshaking {
                if let Some(rank) = events
                    .iter()
                    .position(|event| matches!(event, AgentEvent::SessionStarted { .. }))
                {
                    state.held_start = Some(events.remove(rank));
                }
            }
            let mut drift = Self::take_drift(&mut state);
            let ends_turn = events
                .iter()
                .chain(&drift)
                .any(|event| matches!(event, AgentEvent::TurnEnded { .. }));
            if ends_turn {
                drop(state);
                for event in events.iter_mut().chain(&mut drift) {
                    self.price_turn(event, session_id.as_deref());
                }
                state = lock(&self.state);
            }
            for event in events {
                self.forward(event);
            }
            if let Some(event) = drift {
                self.forward(event);
                drifted = true;
            }
            let requests = state.translator.take_agent_requests();
            let close_now = state.ready && state.closing && !state.translator.prompt_in_flight();
            (requests, close_now)
        };
        self.changed.notify_all();
        if drifted {
            self.kill_child();
            return;
        }
        for request in requests {
            let written = match request {
                AcpAgentRequest::AutoAccept { reply } => self.write_frame(&reply),
                AcpAgentRequest::Unsupported { id, method } => {
                    let message = format!("{METHOD_NOT_FOUND_MESSAGE}: {method}");
                    to_frame(&<JsonRpcResponse>::error(
                        id,
                        CODE_METHOD_NOT_FOUND,
                        message,
                    ))
                    .and_then(|reply| self.write_frame(&reply))
                }
                AcpAgentRequest::Clarify { .. } => Ok(()),
            };
            if let Err(error) = written {
                tracing::warn!(%error, "cannot answer a Hermes ACP request");
            }
        }
        if close_now {
            self.close_and_arm();
        }
    }

    fn check_inactivity(&self) {
        let mut state = lock(&self.state);
        if state.failed
            || !state.translator.prompt_in_flight()
            || state.last_frame.elapsed() < self.inactivity_timeout
        {
            return;
        }
        state.failed = true;
        state.translator.abandon_prompt();
        drop(state);
        self.forward(self.cut_turn(
            true,
            TurnSubtype::Error.as_str(),
            INACTIVITY_MESSAGE.to_string(),
        ));
        self.kill_child();
    }

    /// The exit code of the process: waited for a short grace, then the tree is killed.
    fn reap(&self) -> Option<i32> {
        let mut deadline = Instant::now() + CLOSE_GRACE;
        let mut killed = false;
        loop {
            let polled = lock(&self.child).as_mut().map(|child| child.try_wait());
            match polled {
                Some(Ok(Some(code))) => return Some(code),
                Some(Ok(None)) if Instant::now() < deadline => thread::sleep(CHILD_POLL),
                Some(Ok(None)) if !killed => {
                    lock(&self.state).grace_killed = true;
                    self.kill_child();
                    killed = true;
                    deadline = Instant::now() + CLOSE_GRACE;
                }
                Some(Ok(None)) => return None,
                Some(Err(_)) | None => return None,
            }
        }
    }

    pub(crate) fn finish(&self, stderr: Option<JoinHandle<String>>, panicked: bool) {
        if panicked {
            self.kill_child();
            lock(&self.state).failed = true;
        }
        let mut code = self.reap();
        let tail = join_within(stderr, EXIT_GRACE);
        let mut cut = None;
        let mut unstarted = None;
        let reason = {
            let mut state = lock(&self.state);
            if state.translator.prompt_in_flight() {
                state.translator.abandon_prompt();
                cut = Some(if state.cancelled {
                    (
                        false,
                        TurnSubtype::Interrupted.as_str(),
                        INTERRUPTED_RESULT.to_string(),
                    )
                } else {
                    state.failed = true;
                    (true, TurnSubtype::Error.as_str(), exit_message(code, &tail))
                });
            } else if !state.ready && !state.cancelled && !state.failed {
                state.failed = true;
                state.queued = None;
                unstarted = Some(exit_message(code, &tail));
            }
            if state.cancelled {
                ExitReason::Cancelled
            } else if state.closing && !state.failed {
                ExitReason::Completed
            } else {
                ExitReason::Failed
            }
        };
        let grace_killed = lock(&self.state).grace_killed;
        if reason == ExitReason::Completed && grace_killed {
            code = Some(0);
        }
        if let Some((is_error, subtype, result)) = cut {
            self.forward(self.cut_turn(is_error, subtype, result));
        }
        if let Some(message) = unstarted {
            self.report_start_failure(message);
        }
        *lock(&self.exit.reason) = Some(reason);
        lock(&self.state).ended = true;
        self.changed.notify_all();
        self.exit.ended.notify_all();
        self.forward(AgentEvent::Exited { code, reason });
    }
}

fn exit_message(code: Option<i32>, stderr_tail: &str) -> String {
    let head = match code {
        Some(code) => format!("{EXIT_MESSAGE_PREFIX} {code}"),
        None => NO_EXIT_CODE_MESSAGE.to_string(),
    };
    with_detail(head, stderr_tail)
}

fn pump(
    session: &Arc<HermesAcpSession>,
    lines: &Receiver<Vec<u8>>,
    stderr: Option<JoinHandle<String>>,
) {
    let mut guard = HermesAcpPumpGuard {
        session: session.clone(),
        armed: true,
    };
    read_until_end(
        lines,
        || session.child_exited(),
        |line, _| {
            match line {
                Some(bytes) => session.handle_line(bytes),
                None => {
                    session.check_inactivity();
                    session.check_close_deadline();
                }
            }
            ControlFlow::<()>::Continue(())
        },
    );
    guard.armed = false;
    session.finish(stderr, false);
}

impl AgentControl for HermesAcpControl {
    fn cancel(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let in_flight = {
            let mut state = lock(&session.state);
            if state.ended {
                return Ok(());
            }
            state.cancelled = true;
            state.translator.clear_clarify_batch();
            if !state.ready {
                state.queued = None;
                drop(state);
                session.kill_child();
                return Ok(());
            }
            state.translator.prompt_in_flight()
        };
        if in_flight {
            if session
                .cancel_frame()
                .and_then(|frame| session.try_write_frame(&frame))
                .is_err()
            {
                session.kill_child();
                return Ok(());
            }
            let (state, _) = recover(session.changed.wait_timeout_while(
                lock(&session.state),
                CANCEL_REPLY_WAIT,
                |state| state.translator.prompt_in_flight() && !state.ended,
            ));
            let replied = !state.translator.prompt_in_flight() || state.ended;
            drop(state);
            if !replied {
                session.kill_child();
                return Ok(());
            }
        }
        session.close_and_arm();
        self.finish_cancel()
    }

    fn reply_permission(&self, id: &str, allow: bool) -> Result<(), AgentError> {
        let session = &self.session;
        let reply = lock(&session.state).translator.permission_reply(id, allow);
        match reply {
            Some(reply) => session.write_frame(&reply),
            None => Err(AgentError::NotFound(
                ACP_UNKNOWN_QUESTION_MESSAGE.to_string(),
            )),
        }
    }

    fn wait(&self) -> Result<ExitReason, AgentError> {
        Ok(self.session.exit.wait())
    }

    fn send_message(&self, text: &str, images: &[AgentImage]) -> Result<(), AgentError> {
        let session = &self.session;
        let (id, frame) = {
            let mut state = lock(&session.state);
            if state.ended || state.closing || state.failed {
                return Err(closed_input());
            }
            let joins_turn = state.translator.prompt_in_flight();
            if state.queued.is_some() || (joins_turn && !images.is_empty()) {
                return Err(AgentError::Busy(TURN_RUNNING_MESSAGE.to_string()));
            }
            let persona = if state.prompted {
                None
            } else {
                first_persona(&session.spec)
            };
            state.last_frame = Instant::now();
            if state.ready && !images.is_empty() && !state.image_prompts {
                return Err(AgentError::InvalidReply(
                    IMAGES_UNSUPPORTED_MESSAGE.to_string(),
                ));
            }
            let mut prompt = vec![AcpPromptBlock::Text {
                text: prompt(
                    persona.as_deref(),
                    &with_denied_mcp_note(&session.spec, text),
                ),
            }];
            prompt.extend(images.iter().map(|image| AcpPromptBlock::Image {
                mime_type: image.media_type.clone(),
                data: image.data_base64.clone(),
            }));
            if !state.ready {
                state.queued = Some(prompt);
                state.prompted = true;
                return Ok(());
            }
            let params = AcpPromptParams {
                session_id: state
                    .translator
                    .session_id()
                    .unwrap_or_default()
                    .to_string(),
                prompt,
            };
            register(&mut state, METHOD_SESSION_PROMPT, params)?
        };
        session.transmit(id, &frame)?;
        lock(&session.state).prompted = true;
        Ok(())
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let stopped_prompt = {
            let mut state = lock(&session.state);
            state.translator.clear_clarify_batch();
            if !state.ready {
                if state.queued.take().is_some() {
                    state.prompted = false;
                    drop(state);
                    session.forward(turn_ended(
                        false,
                        TurnSubtype::Interrupted.as_str(),
                        INTERRUPTED_RESULT.to_string(),
                        None,
                    ));
                }
                return Ok(());
            }
            if !state.translator.prompt_in_flight() {
                return Ok(());
            }
            state.translator.prompt_id()
        };
        session.write_frame(&session.cancel_frame()?)?;
        let (state, _) = recover(session.changed.wait_timeout_while(
            lock(&session.state),
            CANCEL_EXIT_WAIT,
            |state| state.translator.prompt_id() == stopped_prompt && !state.ended,
        ));
        let stopped = state.translator.prompt_id() != stopped_prompt || state.ended;
        drop(state);
        if !stopped {
            session.kill_child();
        }
        Ok(())
    }

    fn answer_question(&self, id: &str, answers: &[AgentAnswer]) -> Result<(), AgentError> {
        let session = &self.session;
        let reply = {
            let mut state = lock(&session.state);
            if state.translator.refuses_answer(id, answers) {
                return Err(AgentError::InvalidReply(
                    UNLISTED_CHOICE_MESSAGE.to_string(),
                ));
            }
            state.translator.clarify_reply(id, answers)
        };
        match reply {
            Some(reply) => session.write_frame(&reply),
            None => Err(AgentError::NotFound(
                ACP_UNKNOWN_QUESTION_MESSAGE.to_string(),
            )),
        }
    }

    fn close_input(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let idle = {
            let mut state = lock(&session.state);
            state.closing = true;
            state.ready && !state.translator.prompt_in_flight()
        };
        if idle {
            session.close_and_arm();
        }
        Ok(())
    }
}

impl HermesAcpControl {
    /// Waits for the process to leave after its input closed, then kills what is left.
    fn finish_cancel(&self) -> Result<(), AgentError> {
        let session = &self.session;
        let (state, _) = recover(session.changed.wait_timeout_while(
            lock(&session.state),
            CANCEL_EXIT_WAIT,
            |state| !state.ended,
        ));
        let ended = state.ended;
        drop(state);
        if !ended {
            session.kill_child();
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_acp_tests.rs"]
mod tests;
