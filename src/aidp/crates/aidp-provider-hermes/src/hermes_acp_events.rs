//! Translation of `hermes acp` JSON-RPC frames into the neutral events of `aidp-agents`.
//! Checked against Hermes Agent 0.23.5 captures: replayed history, background turns, clarify cards.

use std::collections::HashMap;

use aidp_agents::{AgentAnswer, AgentEvent, AgentTask, TokenUsage};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::lenient::read;
use crate::models::acp_answer_schema::AcpAnswerSchema;
use crate::models::acp_chunk::AcpChunk;
use crate::models::acp_clarify_card::AcpClarifyCard;
use crate::models::acp_clarify_item::AcpClarifyItem;
use crate::models::acp_config_option::AcpConfigOption;
use crate::models::acp_permission_option::AcpPermissionOption;
use crate::models::acp_plan_entry::AcpPlanEntry;
use crate::models::acp_prompt_result::AcpPromptResult;
use crate::models::acp_request_params::AcpRequestParams;
use crate::models::acp_session_result::AcpSessionResult;
use crate::models::acp_tool_call::AcpToolCall;
use crate::models::acp_usage::AcpUsage;
use crate::models::constants::hermes_acp::{
    ANSI_ESCAPE, CLARIFY_PREFIX, CLARIFY_TOOL, CONTENT_SEPARATOR, CUSTOM_PROVIDER_PREFIX,
    DELEGATE_TOOL, EDIT_APPROVAL_PREFIX, JOINED_NOTICE, METHOD_ELICITATION,
    METHOD_REQUEST_PERMISSION, METHOD_SESSION_LOAD, METHOD_SESSION_NEW, METHOD_SESSION_PROMPT,
    METHOD_SESSION_UPDATE, MODEL_OPTION_ID, MODEL_PROVIDER_JOINER, MULTI_SELECT_SEPARATOR,
    NOTICE_MODE, NUMBER_SEPARATOR, OPTION_ALLOW_ONCE, OPTION_REJECT_ONCE, OPTION_SKIP,
    PROVIDER_SEPARATOR, QUEUED_NOTICE_PREFIX, RECOMMENDED_SUFFIX, REVIEW_MARKER, REVIEW_TOOL,
    SKILL_LOADING_PREFIX, SKILL_NAME_END, SKILL_VIEW_TOOL, TITLE_SEPARATOR, TYPE_ARRAY,
};
use crate::models::enums::acp_permission_kind::AcpPermissionKind;
use crate::models::enums::acp_session_update::AcpSessionUpdate;
use crate::models::enums::acp_stop_reason::AcpStopReason;
use crate::models::enums::acp_tool_status::AcpToolStatus;
use crate::models::enums::AcpAgentRequest;
use crate::models::enums::PendingClarifyKind;
use crate::models::neutral_question::NeutralQuestion;
use crate::models::{
    cancelled_reply, elicitation_reply, selected_reply, HermesAcpTranslator, ModelResolution,
    PendingClarify, PendingClarifyBatch, PendingClarifyQuestion, PendingPermission,
};
use aidp_provider_stdio::models::constants::child_process::{
    ERROR_SUBTYPE, INTERRUPTED_SUBTYPE, SUCCESS_SUBTYPE,
};

/// The reply to send; one that cannot be serialized is logged and never sent as `null`.
fn writable(reply: serde_json::Result<Value>) -> Option<Value> {
    reply
        .inspect_err(|error| tracing::warn!(%error, "cannot write a Hermes ACP reply"))
        .ok()
}

/// A background self-improvement review line of Hermes (printed on stderr in ACP) as a tool call and its result under `id`; none for any other line.
pub(crate) fn review_events(line: &str, id: &str) -> Vec<AgentEvent> {
    let mut plain = String::new();
    let mut in_escape = false;
    for character in line.chars() {
        match (in_escape, character) {
            (_, ANSI_ESCAPE) => in_escape = true,
            (true, letter) if letter.is_ascii_alphabetic() => in_escape = false,
            (true, _) => {}
            (false, other) => plain.push(other),
        }
    }
    let Some((_, summary)) = plain.split_once(REVIEW_MARKER) else {
        return Vec::new();
    };
    let summary = summary.trim();
    if summary.is_empty() {
        return Vec::new();
    }
    vec![
        AgentEvent::ToolUse {
            id: id.to_string(),
            name: REVIEW_TOOL.to_string(),
            input: json!({ "summary": summary }),
        },
        AgentEvent::ToolResult {
            id: id.to_string(),
            output: Value::String(summary.to_string()),
            is_error: false,
        },
    ]
}

/// A model id without its provider prefix: `anthropic:x` gives `x`, `custom:a:b:c` gives `b:c`.
pub fn strip_provider(value: &str) -> String {
    let prefixes = if value.starts_with(CUSTOM_PROVIDER_PREFIX) {
        2
    } else {
        1
    };
    let mut rest = value;
    for _ in 0..prefixes {
        match rest.split_once(PROVIDER_SEPARATOR) {
            Some((_, tail)) => rest = tail,
            None => return value.to_string(),
        }
    }
    rest.to_string()
}

pub(crate) fn model_of(config_options: &Value) -> Option<String> {
    AcpConfigOption::find(config_options, MODEL_OPTION_ID)?
        .current_value
        .as_deref()
        .map(strip_provider)
}

/// The values of the model picker in `config_options`.
fn model_choices_of(config_options: &Value) -> Vec<String> {
    AcpConfigOption::find(config_options, MODEL_OPTION_ID)
        .map(|option| option.values().filter_map(|item| item.value).collect())
        .unwrap_or_default()
}

/// True when the provider part of `choice` is `provider`, `provider-...` or `custom:provider`.
fn provider_matches(choice: &str, provider: &str) -> bool {
    let model = strip_provider(choice);
    let part = choice
        .strip_suffix(model.as_str())
        .unwrap_or_default()
        .trim_end_matches(PROVIDER_SEPARATOR);
    part == provider
        || part.starts_with(&format!("{provider}{MODEL_PROVIDER_JOINER}"))
        || part == format!("{CUSTOM_PROVIDER_PREFIX}{provider}")
}

fn picked<'a>(choices: &'a [String], provider: Option<&str>, model: &str) -> Option<&'a String> {
    choices.iter().find(|choice| {
        strip_provider(choice) == model
            && provider.is_none_or(|provider| provider_matches(choice, provider))
    })
}

/// The picker value for `requested` under `provider`: an exact model, else the model minus an
/// effort suffix (the suffix becomes the effort), else `provider:requested` for Hermes to resolve.
pub fn resolve_model(
    choices: &[String],
    provider: Option<&str>,
    requested: &str,
    efforts: &[&str],
) -> ModelResolution {
    if let Some(choice) = picked(choices, provider, requested) {
        return ModelResolution {
            value: choice.clone(),
            bare: requested.to_string(),
            effort: None,
        };
    }
    for effort in efforts {
        let suffix = format!("{MODEL_PROVIDER_JOINER}{effort}");
        let Some(base) = requested.strip_suffix(suffix.as_str()) else {
            continue;
        };
        if let Some(choice) = picked(choices, provider, base) {
            return ModelResolution {
                value: choice.clone(),
                bare: base.to_string(),
                effort: Some((*effort).to_string()),
            };
        }
    }
    ModelResolution {
        value: provider.map_or_else(
            || requested.to_string(),
            |provider| format!("{provider}{PROVIDER_SEPARATOR}{requested}"),
        ),
        bare: requested.to_string(),
        effort: None,
    }
}

fn content_text(content: &Value) -> String {
    content
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item["content"]["text"].as_str())
                .collect::<Vec<_>>()
                .join(CONTENT_SEPARATOR)
        })
        .unwrap_or_default()
}

/// A tool result output: the text, or content blocks (text and Claude-shaped base64 images) when
/// the result carries images, so the host can show them.
fn tool_output(content: &Value) -> Value {
    let images: Vec<Value> = content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["content"]["type"] == "image")
        .filter_map(|item| {
            let data = item["content"]["data"].as_str()?;
            let media = item["content"]["mimeType"].as_str()?;
            Some(serde_json::json!({
                "type": "image",
                "source": {"type": "base64", "media_type": media, "data": data},
            }))
        })
        .collect();
    let text = content_text(content);
    if images.is_empty() {
        return Value::String(text);
    }
    let mut blocks = vec![serde_json::json!({"type": "text", "text": text})];
    blocks.extend(images);
    Value::Array(blocks)
}

/// The text of the error of a JSON-RPC reply, when it is one: `data.details`, else `message`.
pub(crate) fn error_text(frame: &Value) -> Option<String> {
    let error = frame.get("error").filter(|error| !error.is_null())?;
    Some(error_detail(error).unwrap_or_default())
}

fn error_detail(error: &Value) -> Option<String> {
    error["data"]["details"]
        .as_str()
        .or_else(|| error["message"].as_str())
        .map(str::to_string)
}

fn strip_recommended(label: &str) -> &str {
    label.strip_suffix(RECOMMENDED_SUFFIX).unwrap_or(label)
}

fn match_enum_label(chosen: &str, enum_labels: &[String]) -> String {
    enum_labels
        .iter()
        .find(|label| {
            label.as_str() == chosen || strip_recommended(label) == strip_recommended(chosen)
        })
        .cloned()
        .unwrap_or_else(|| chosen.to_string())
}

/// A multiple choice reply arrives joined: the longest run naming a known option stays whole.
fn clean_labels(labels: &[String], options: &[String], multi_select: bool) -> Vec<String> {
    let known = |text: &str| {
        let text = strip_recommended(text.trim());
        options
            .iter()
            .any(|option| strip_recommended(option) == text)
    };
    let mut out = Vec::new();
    for item in labels {
        let parts: Vec<&str> = if multi_select {
            item.split(MULTI_SELECT_SEPARATOR).collect()
        } else {
            vec![item]
        };
        let mut start = 0;
        while start < parts.len() {
            let end = (start + 1..=parts.len())
                .rev()
                .find(|end| known(&parts[start..*end].join(MULTI_SELECT_SEPARATOR)))
                .unwrap_or(start + 1);
            let label = parts[start..end].join(MULTI_SELECT_SEPARATOR);
            if !label.trim().is_empty() {
                out.push(label.trim().to_string());
            }
            start = end;
        }
    }
    out
}

fn elicitation_answer_value(
    labels: &[String],
    enum_labels: &[String],
    multi_select: bool,
) -> Option<Value> {
    let matched: Vec<String> = labels
        .iter()
        .map(|label| match_enum_label(label, enum_labels))
        .collect();
    if matched.is_empty() {
        return None;
    }
    if multi_select {
        Some(json!(matched))
    } else {
        Some(json!(matched.join(MULTI_SELECT_SEPARATOR)))
    }
}

fn parse_clarify_batch(update: &AcpToolCall) -> Option<PendingClarifyBatch> {
    let tool_call_id = update.tool_call_id.clone()?;
    let parsed: Value = serde_json::from_str(&content_text(&update.content)).ok()?;
    let items = read::<AcpClarifyCard>(&parsed).questions;
    if items.len() < 2 {
        return None;
    }
    let mut questions = Vec::with_capacity(items.len());
    for item in &items {
        let item = read::<AcpClarifyItem>(item);
        let question = item.question.as_deref()?.trim();
        if question.is_empty() {
            return None;
        }
        questions.push(PendingClarifyQuestion {
            question: question.to_string(),
            choices: item
                .choices
                .iter()
                .filter_map(|choice| choice.as_str().map(str::to_string))
                .collect(),
            multi_select: item.multi_select.unwrap_or(false),
        });
    }
    Some(PendingClarifyBatch {
        tool_call_id,
        questions,
        active: false,
        answers: HashMap::new(),
    })
}

fn request_id_text(id: &Value) -> String {
    id.as_str().map_or_else(|| id.to_string(), str::to_string)
}

fn tool_input(update: &AcpToolCall, name: &str) -> Value {
    let text = content_text(&update.content);
    let mut input = json!({
        "title": update.title,
        "kind": update.kind,
        "locations": update.locations,
        "content": update.content,
    });
    if name == SKILL_VIEW_TOOL {
        let skill = text
            .split_once(SKILL_LOADING_PREFIX)
            .and_then(|(_, rest)| rest.split(SKILL_NAME_END).next());
        input["name"] = json!(skill);
    } else if name == DELEGATE_TOOL {
        let tasks: Vec<Value> = update.raw_input["tasks"]
            .as_array()
            .filter(|tasks| !tasks.is_empty())
            .cloned()
            .unwrap_or_else(|| {
                text.lines()
                    .filter_map(|line| line.split_once(NUMBER_SEPARATOR))
                    .filter(|(rank, _)| {
                        !rank.is_empty() && rank.bytes().all(|byte| byte.is_ascii_digit())
                    })
                    .map(|(_, goal)| json!({"goal": goal}))
                    .collect()
            });
        input["tasks"] = json!(tasks);
    }
    input
}

pub(crate) fn turn_ended(
    is_error: bool,
    subtype: &str,
    result: String,
    usage: Option<TokenUsage>,
) -> AgentEvent {
    AgentEvent::TurnEnded {
        is_error,
        subtype: Some(subtype.to_string()),
        result,
        cost_usd: None,
        usage,
        duration_ms: None,
    }
}

fn usage_of(usage: &Value) -> Option<TokenUsage> {
    usage.as_object()?;
    let usage = read::<AcpUsage>(usage);
    let input = usage.input_tokens.unwrap_or(0);
    let output = usage.output_tokens.unwrap_or(0);
    let cache_read = usage.cached_read_tokens.unwrap_or(0);
    Some(TokenUsage {
        input,
        output,
        cache_read,
        cache_creation: usage
            .total_tokens
            .unwrap_or(0)
            .saturating_sub(input)
            .saturating_sub(cache_read)
            .saturating_sub(output),
    })
}

impl HermesAcpTranslator {
    /// Records a frame the client sent: its request id and method, and the session it loads.
    pub fn observe_outgoing(&mut self, frame: &Value) {
        let (Some(id), Some(method)) = (frame["id"].as_u64(), frame["method"].as_str()) else {
            return;
        };
        self.pending_methods.insert(id, method.to_string());
        if method == METHOD_SESSION_PROMPT && self.prompt_in_flight() {
            self.joined_prompts.push(id);
        } else if method == METHOD_SESSION_PROMPT {
            self.prompt_id = Some(id);
            self.reset_turn();
        } else if method == METHOD_SESSION_LOAD {
            self.session_id = read::<AcpSessionResult>(&frame["params"]).session_id;
        }
    }

    /// The events of one frame the viewer sent; its requests wait in `take_agent_requests`.
    pub fn translate_incoming(&mut self, frame: &Value) -> Vec<AgentEvent> {
        match (frame["method"].as_str(), frame.get("id")) {
            (Some(METHOD_SESSION_UPDATE), None) => self.update(&frame["params"]["update"]),
            (Some(method), Some(id)) => self.agent_request(method, id, &frame["params"]),
            (None, Some(id)) => id
                .as_u64()
                .and_then(|id| self.pending_methods.remove(&id).map(|method| (id, method)))
                .map(|(id, method)| self.reply(id, &method, frame))
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    /// Whether the card can only take one of its options and `answers` is another, free, text.
    pub fn refuses_answer(&self, request_id: &str, answers: &[AgentAnswer]) -> bool {
        let choice = answers
            .first()
            .map(|answer| answer.labels.join(MULTI_SELECT_SEPARATOR))
            .unwrap_or_default();
        !choice.trim().is_empty()
            && self.clarifies.iter().any(|pending| {
                pending.request_id == request_id
                    && pending.kind != PendingClarifyKind::Elicitation
                    && !pending
                        .options
                        .iter()
                        .any(|(id, name)| *id == choice || *name == choice)
            })
    }

    /// The reply to a clarify card from neutral answers; saves multi-question answers for later elicitations.
    pub fn clarify_reply(&mut self, request_id: &str, answers: &[AgentAnswer]) -> Option<Value> {
        let rank = self
            .clarifies
            .iter()
            .position(|pending| pending.request_id == request_id)?;
        let PendingClarify {
            id,
            options,
            kind,
            multi_select,
            question,
            ..
        } = self.clarifies.remove(rank);
        if kind == PendingClarifyKind::Elicitation {
            let enum_labels: Vec<String> = options.into_iter().map(|(_, label)| label).collect();
            let raw_labels: Vec<String> =
                if let Some(batch) = self.clarify_batch.as_mut().filter(|batch| batch.active) {
                    for answer in answers {
                        if !answer.labels.is_empty() {
                            batch
                                .answers
                                .insert(answer.question.clone(), answer.labels.clone());
                        }
                    }
                    question
                        .as_deref()
                        .and_then(|text| batch.answers.remove(text))
                        .unwrap_or_default()
                } else {
                    let chosen = question
                        .as_deref()
                        .and_then(|text| answers.iter().find(|answer| answer.question == text))
                        .or_else(|| answers.first());
                    chosen
                        .map(|answer| answer.labels.clone())
                        .unwrap_or_default()
                };
            let labels = clean_labels(&raw_labels, &enum_labels, multi_select);
            let answer = elicitation_answer_value(&labels, &enum_labels, multi_select);
            return writable(elicitation_reply(&id, answer));
        }
        let choice = answers
            .first()
            .map(|answer| answer.labels.join(MULTI_SELECT_SEPARATOR));
        let choice_ref = choice.as_deref();
        let option_id = options
            .iter()
            .find(|(id, name)| Some(id.as_str()) == choice_ref || Some(name.as_str()) == choice_ref)
            .map_or(OPTION_SKIP, |(id, _)| id.as_str());
        writable(selected_reply(&id, option_id))
    }

    /// The reply to a relayed permission request: the allow option, else the reject option, else a cancel.
    pub fn permission_reply(&mut self, request_id: &str, allow: bool) -> Option<Value> {
        let rank = self
            .permissions
            .iter()
            .position(|pending| pending.request_id == request_id)?;
        let pending = self.permissions.remove(rank);
        let option = if allow {
            pending.allow_option_id
        } else {
            pending.reject_option_id
        };
        writable(match option {
            Some(option_id) => selected_reply(&pending.id, &option_id),
            None => cancelled_reply(&pending.id),
        })
    }

    fn update(&mut self, update: &Value) -> Vec<AgentEvent> {
        let update = AcpSessionUpdate::deserialize(update).unwrap_or(AcpSessionUpdate::Other);
        match update {
            AcpSessionUpdate::ConfigOptionUpdate { config_options } => {
                self.model = model_of(&config_options).or(self.model.take());
                Vec::new()
            }
            AcpSessionUpdate::AvailableCommandsUpdate { available_commands }
                if !self.commands_sent =>
            {
                self.commands_sent = true;
                vec![AgentEvent::Capabilities {
                    slash_commands: available_commands,
                    skills: Value::Null,
                    mcp_servers: Value::Null,
                    agents: Value::Null,
                }]
            }
            _ if self.loading() => Vec::new(),
            AcpSessionUpdate::Plan { entries } => vec![AgentEvent::TasksChanged {
                tasks: entries
                    .iter()
                    .enumerate()
                    .map(|(rank, entry)| {
                        let entry = read::<AcpPlanEntry>(entry);
                        AgentTask {
                            id: (rank + 1).to_string(),
                            subject: entry.content.unwrap_or_default(),
                            status: entry.status,
                        }
                    })
                    .collect(),
            }],
            AcpSessionUpdate::CurrentModeUpdate { current_mode_id } => current_mode_id
                .map(|mode| AgentEvent::Notice {
                    subtype: NOTICE_MODE.to_string(),
                    provider_session_id: None,
                    model: None,
                    permission_mode: Some(mode),
                    tools: Value::Null,
                })
                .into_iter()
                .collect(),
            AcpSessionUpdate::AgentMessageChunk(chunk) => self.message_chunk(chunk),
            AcpSessionUpdate::AgentThoughtChunk(chunk) => chunk
                .content
                .and_then(|content| content.text)
                .map(|text| AgentEvent::Thinking { text })
                .into_iter()
                .collect(),
            AcpSessionUpdate::ToolCall(call) => {
                let title = call.title.as_str().unwrap_or_default();
                let name = title
                    .split_once(TITLE_SEPARATOR)
                    .map_or(title, |(name, _)| name);
                if name == CLARIFY_TOOL {
                    self.clarify_batch = parse_clarify_batch(&call);
                }
                vec![AgentEvent::ToolUse {
                    id: call.tool_call_id.clone().unwrap_or_default(),
                    name: name.to_string(),
                    input: tool_input(&call, name),
                }]
            }
            AcpSessionUpdate::ToolCallUpdate(call) => {
                let event = Self::tool_result(&call);
                if let Some(AgentEvent::ToolResult { ref id, .. }) = event {
                    if self
                        .clarify_batch
                        .as_ref()
                        .is_some_and(|batch| batch.tool_call_id == *id)
                    {
                        self.clarify_batch = None;
                    }
                }
                event.into_iter().collect()
            }
            AcpSessionUpdate::UsageUpdate { used, size } => vec![AgentEvent::ContextUsage {
                tokens: used.unwrap_or(0),
                model: self.model.clone(),
                window: size.filter(|size| *size > 0),
            }],
            AcpSessionUpdate::AvailableCommandsUpdate { .. } | AcpSessionUpdate::Other => {
                Vec::new()
            }
        }
    }

    fn message_chunk(&mut self, chunk: AcpChunk) -> Vec<AgentEvent> {
        let Some(text) = chunk.content.and_then(|content| content.text) else {
            return Vec::new();
        };
        if text == JOINED_NOTICE || text.starts_with(QUEUED_NOTICE_PREFIX) {
            return Vec::new();
        }
        if chunk.message_id != self.message_id {
            self.message_id = chunk.message_id;
            self.message_text.clear();
        }
        self.message_text.push_str(&text);
        vec![AgentEvent::Text { text }]
    }

    fn tool_result(update: &AcpToolCall) -> Option<AgentEvent> {
        let id = update.tool_call_id.as_deref()?;
        let status = update.status?;
        if id.starts_with(EDIT_APPROVAL_PREFIX) {
            return None;
        }
        Some(AgentEvent::ToolResult {
            id: id.to_string(),
            output: tool_output(&update.content),
            is_error: status == AcpToolStatus::Failed,
        })
    }

    fn agent_request(&mut self, method: &str, id: &Value, params: &Value) -> Vec<AgentEvent> {
        let params_read = read::<AcpRequestParams>(params);
        let tool_call = &params_read.tool_call;
        let options: Vec<AcpPermissionOption> = params_read.options.iter().map(read).collect();
        let picked_option = |once: &str, kind: AcpPermissionKind| {
            options
                .iter()
                .find(|option| option.option_id.as_deref() == Some(once))
                .or_else(|| options.iter().find(|option| option.kind == Some(kind)))
                .and_then(|option| option.option_id.as_deref())
        };
        let allowed = picked_option(OPTION_ALLOW_ONCE, AcpPermissionKind::Allow);
        let unsupported = || AcpAgentRequest::Unsupported {
            id: id.clone(),
            method: method.to_string(),
        };
        if method == METHOD_ELICITATION {
            return self.elicitation(id, params);
        }
        if method != METHOD_REQUEST_PERMISSION {
            self.agent_requests.push(unsupported());
            return Vec::new();
        }
        if read::<AcpToolCall>(tool_call)
            .tool_call_id
            .is_some_and(|tool_call_id| tool_call_id.starts_with(CLARIFY_PREFIX))
        {
            let request_id = request_id_text(id);
            let choices: Vec<(String, String)> = options
                .iter()
                .map(|option| {
                    let text = |field: &Option<String>| field.clone().unwrap_or_default();
                    (text(&option.option_id), text(&option.name))
                })
                .collect();
            let questions = json!([NeutralQuestion::new(
                tool_call["title"].clone(),
                choices.iter().map(|(_, name)| name),
                None,
            )]);
            self.clarifies.push(PendingClarify {
                request_id: request_id.clone(),
                id: id.clone(),
                options: choices,
                kind: PendingClarifyKind::Permission,
                multi_select: false,
                question: None,
            });
            self.agent_requests.push(AcpAgentRequest::Clarify {
                request_id: request_id.clone(),
            });
            return vec![AgentEvent::Question {
                id: request_id,
                questions,
            }];
        }
        if self.ask_permissions {
            let rejected = picked_option(OPTION_REJECT_ONCE, AcpPermissionKind::Reject);
            let request_id = request_id_text(id);
            self.permissions.push(PendingPermission {
                request_id: request_id.clone(),
                id: id.clone(),
                allow_option_id: allowed.map(str::to_string),
                reject_option_id: rejected.map(str::to_string),
            });
            self.agent_requests.push(AcpAgentRequest::Clarify {
                request_id: request_id.clone(),
            });
            let tool = tool_call["title"]
                .as_str()
                .or_else(|| tool_call["kind"].as_str())
                .unwrap_or_default()
                .to_string();
            return vec![AgentEvent::PermissionRequest {
                id: request_id,
                tool,
                input: tool_call.clone(),
            }];
        }
        let request = match allowed {
            Some(option_id) => writable(selected_reply(id, option_id))
                .map(|reply| AcpAgentRequest::AutoAccept { reply }),
            None => Some(unsupported()),
        };
        self.agent_requests.extend(request);
        Vec::new()
    }

    fn elicitation(&mut self, id: &Value, params: &Value) -> Vec<AgentEvent> {
        let schema = params
            .pointer("/requestedSchema/properties/answer")
            .map(read::<AcpAnswerSchema>)
            .unwrap_or_default();
        let multi_select = schema.kind.as_deref() == Some(TYPE_ARRAY);
        let choices = if multi_select {
            schema.items.map(|items| items.choices).unwrap_or_default()
        } else {
            schema.choices
        };
        let labels: Vec<String> = choices
            .iter()
            .filter_map(|label| label.as_str().map(str::to_string))
            .collect();
        let message = read::<AcpRequestParams>(params).message.unwrap_or_default();
        let message = message.as_str();
        let mut grouped_questions: Option<Value> = None;
        if let Some(batch) = self.clarify_batch.as_mut() {
            let matches_batch = batch
                .questions
                .iter()
                .any(|question| question.question == message);
            if matches_batch && batch.active {
                if let Some(saved) = batch.answers.remove(message) {
                    let cleaned = clean_labels(&saved, &labels, multi_select);
                    if let Some(answer) = elicitation_answer_value(&cleaned, &labels, multi_select)
                    {
                        self.agent_requests.extend(
                            writable(elicitation_reply(id, Some(answer)))
                                .map(|reply| AcpAgentRequest::AutoAccept { reply }),
                        );
                        return Vec::new();
                    }
                }
            } else if matches_batch {
                batch.active = true;
                grouped_questions = Some(json!(batch
                    .questions
                    .iter()
                    .map(|item| {
                        let (item_labels, item_multi) = if item.question == message {
                            (labels.as_slice(), multi_select)
                        } else {
                            (item.choices.as_slice(), item.multi_select)
                        };
                        NeutralQuestion::new(json!(item.question), item_labels, Some(item_multi))
                    })
                    .collect::<Vec<_>>()));
            } else {
                self.clarify_batch = None;
            }
        }
        let questions = grouped_questions.unwrap_or_else(|| {
            json!([NeutralQuestion::new(
                json!(message),
                &labels,
                Some(multi_select)
            )])
        });
        let request_id = request_id_text(id);
        self.clarifies.push(PendingClarify {
            request_id: request_id.clone(),
            id: id.clone(),
            options: labels
                .into_iter()
                .map(|label| (label.clone(), label))
                .collect(),
            kind: PendingClarifyKind::Elicitation,
            multi_select,
            question: Some(message.to_string()),
        });
        self.agent_requests.push(AcpAgentRequest::Clarify {
            request_id: request_id.clone(),
        });
        vec![AgentEvent::Question {
            id: request_id,
            questions,
        }]
    }

    fn reply(&mut self, id: u64, method: &str, frame: &Value) -> Vec<AgentEvent> {
        let failure = error_detail(&frame["error"]);
        if method == METHOD_SESSION_PROMPT {
            return self.prompt_reply(id, failure, &frame["result"]);
        }
        let is_start = method == METHOD_SESSION_NEW || method == METHOD_SESSION_LOAD;
        let result = read::<AcpSessionResult>(&frame["result"]);
        if let Some(model) = model_of(&result.config_options) {
            self.model = Some(model);
        }
        let choices = model_choices_of(&result.config_options);
        if !choices.is_empty() {
            self.model_choices = choices;
        }
        match (failure, is_start) {
            (Some(message), true) => {
                self.start_error.get_or_insert_with(|| message.clone());
                vec![AgentEvent::Log {
                    line: format!("{method}: {message}"),
                }]
            }
            (Some(message), false) => vec![AgentEvent::Log {
                line: format!("{method}: {message}"),
            }],
            (None, true) => {
                if let Some(session_id) = result.session_id {
                    self.session_id = Some(session_id);
                }
                vec![AgentEvent::SessionStarted {
                    provider_session_id: self.session_id.clone(),
                    model: self.model.clone(),
                    permission_mode: None,
                    tools: Value::Null,
                }]
            }
            (None, false) => Vec::new(),
        }
    }

    fn prompt_reply(
        &mut self,
        id: u64,
        failure: Option<String>,
        result: &Value,
    ) -> Vec<AgentEvent> {
        self.joined_prompts.retain(|joined| *joined != id);
        if self.prompt_id == Some(id) {
            self.prompt_id =
                (!self.joined_prompts.is_empty()).then(|| self.joined_prompts.remove(0));
        }
        if self.prompt_in_flight() {
            return failure
                .map(|message| AgentEvent::Log {
                    line: format!("{METHOD_SESSION_PROMPT}: {message}"),
                })
                .into_iter()
                .collect();
        }
        let reply = std::mem::take(&mut self.message_text).trim().to_string();
        self.reset_turn();
        if let Some(message) = failure {
            return vec![turn_ended(true, ERROR_SUBTYPE, message, None)];
        }
        let result = read::<AcpPromptResult>(result);
        let stop = result.stop_reason;
        let is_error = matches!(
            stop,
            Some(AcpStopReason::Refusal | AcpStopReason::MaxTokens)
        );
        let subtype = if is_error {
            ERROR_SUBTYPE
        } else if stop == Some(AcpStopReason::Cancelled) {
            INTERRUPTED_SUBTYPE
        } else {
            SUCCESS_SUBTYPE
        };
        vec![turn_ended(
            is_error,
            subtype,
            reply,
            usage_of(&result.usage),
        )]
    }
}

#[cfg(test)]
#[path = "../tests/unit/hermes_acp_events_tests.rs"]
mod tests;
