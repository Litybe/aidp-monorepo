//! Methods, update kinds and values of the `hermes acp` JSON-RPC protocol.

use std::time::Duration;

use crate::models::enums::HermesTransport;

pub const METHOD_SESSION_NEW: &str = "session/new";
pub const METHOD_SESSION_LOAD: &str = "session/load";
pub const METHOD_SESSION_PROMPT: &str = "session/prompt";
pub const METHOD_SESSION_UPDATE: &str = "session/update";
pub const METHOD_REQUEST_PERMISSION: &str = "session/request_permission";
pub const METHOD_ELICITATION: &str = "elicitation/create";

/// What Hermes says as the agent when a message joins the running turn: a receipt, not a reply.
pub const JOINED_NOTICE: &str = "Redirected the active turn with your correction.";
pub const QUEUED_NOTICE_PREFIX: &str = "Queued for the next turn. (";
pub const UPDATE_MESSAGE_CHUNK: &str = "agent_message_chunk";
pub const UPDATE_THOUGHT_CHUNK: &str = "agent_thought_chunk";
pub const UPDATE_TOOL_CALL: &str = "tool_call";
pub const UPDATE_TOOL_CALL_UPDATE: &str = "tool_call_update";
pub const UPDATE_USAGE: &str = "usage_update";
pub const UPDATE_COMMANDS: &str = "available_commands_update";
pub const UPDATE_PLAN: &str = "plan";
pub const UPDATE_MODE: &str = "current_mode_update";
pub const UPDATE_CONFIG_OPTION: &str = "config_option_update";

pub const STATUS_COMPLETED: &str = "completed";
pub const STATUS_FAILED: &str = "failed";
pub const STOP_CANCELLED: &str = "cancelled";
pub const STOP_REFUSAL: &str = "refusal";
pub const STOP_MAX_TOKENS: &str = "max_tokens";

pub const MODEL_OPTION_ID: &str = "model";
pub const CUSTOM_PROVIDER_PREFIX: &str = "custom:";
pub const PROVIDER_SEPARATOR: char = ':';

pub const EDIT_APPROVAL_PREFIX: &str = "edit-approval-";
pub const CLARIFY_PREFIX: &str = "clarify-";
pub const CLARIFY_TOOL: &str = "clarify";
pub const RECOMMENDED_SUFFIX: &str = " (Recommended)";
pub const KEY_QUESTIONS: &str = "questions";
pub const KEY_QUESTION: &str = "question";
pub const KEY_CHOICES: &str = "choices";
pub const KEY_MULTI_SELECT: &str = "multi_select";
pub const KEY_MESSAGE: &str = "message";
pub const KEY_ANSWER: &str = "answer";
pub const KEY_ENUM: &str = "enum";
pub const KEY_ITEMS: &str = "items";
pub const KEY_PROPERTIES: &str = "properties";
pub const KEY_TYPE: &str = "type";
pub const TYPE_ARRAY: &str = "array";
pub const OPTION_ALLOW_ONCE: &str = "allow_once";
pub const OPTION_KIND_ALLOW_PREFIX: &str = "allow_";
pub const OPTION_SKIP: &str = "skip";
pub const OUTCOME_SELECTED: &str = "selected";
pub const OUTCOME_CANCELLED: &str = "cancelled";
pub const ACTION_ACCEPT: &str = "accept";
pub const ACTION_CANCEL: &str = "cancel";
pub const OPTION_REJECT_ONCE: &str = "reject_once";
pub const OPTION_KIND_REJECT_PREFIX: &str = "reject_";
pub const KEY_REQUESTED_SCHEMA: &str = "requestedSchema";
pub const KEY_CURRENT_MODE_ID: &str = "currentModeId";
pub const NOTICE_MODE: &str = "current_mode";
pub const MULTI_SELECT_SEPARATOR: &str = ", ";
pub const JSON_RPC_VERSION: &str = "2.0";

pub const REVIEW_MARKER: &str = "Self-improvement review:";
pub const REVIEW_TOOL: &str = "self_improvement_review";
pub const REVIEW_ID_PREFIX: &str = "review-";
pub const KEY_REVIEW_SUMMARY: &str = "summary";
pub const ANSI_ESCAPE: char = '\u{1b}';

pub const SKILL_VIEW_TOOL: &str = "skill_view";
pub const DELEGATE_TOOL: &str = "delegate_task";
pub const SKILL_LOADING_PREFIX: &str = "Loading skill '";
pub const SKILL_NAME_END: char = '\'';
pub const TITLE_SEPARATOR: &str = ": ";
pub const NUMBER_SEPARATOR: &str = ". ";
pub const CONTENT_SEPARATOR: &str = "\n";

pub const METHOD_INITIALIZE: &str = "initialize";
pub const METHOD_SET_CONFIG: &str = "session/set_config_option";
pub const METHOD_CANCEL: &str = "session/cancel";
pub const ACP_COMMAND: &str = "acp";
pub const PROTOCOL_VERSION: u32 = 1;
pub const CLIENT_NAME: &str = "aidp";
pub const CLIENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const CONFIG_EFFORT: &str = "reasoning_effort";
pub const CONFIG_EDIT_POLICY: &str = "edit_approval_policy";
pub const EDIT_POLICY_SESSION: &str = "session";
pub const YOLO_ENV: &str = "HERMES_YOLO_MODE";
pub const YOLO_ENV_VALUE: &str = "1";
pub const AUTO_MODEL: &str = "auto";
pub const METHOD_NOT_FOUND_CODE: i64 = -32601;
pub const METHOD_NOT_FOUND_MESSAGE: &str = "method not found";

/// Environment variable that picks the transport, read when a session starts.
pub const TRANSPORT_ENV: &str = "AIDP_HERMES_TRANSPORT";
pub const TRANSPORT_ACP: &str = "acp";
pub const TRANSPORT_STREAM_JSON: &str = "stream-json";
pub const DEFAULT_TRANSPORT: HermesTransport = HermesTransport::Acp;

/// How long a cancel waits for the reply of the running prompt.
pub const CANCEL_REPLY_WAIT: Duration = Duration::from_secs(5);
/// How long a cancel waits for the process to exit once its input is closed.
pub const CANCEL_EXIT_WAIT: Duration = Duration::from_secs(2);

/// How often the pump and the exit wait look at the child.
pub const CHILD_POLL: Duration = Duration::from_millis(50);

pub const KEY_SESSION_ID: &str = "sessionId";
pub const KEY_SESSION_UPDATE: &str = "sessionUpdate";
pub const KEY_TOOL_CALL_ID: &str = "toolCallId";
pub const KEY_TOOL_CALL: &str = "toolCall";
pub const KEY_OPTION_ID: &str = "optionId";
pub const KEY_STOP_REASON: &str = "stopReason";
pub const KEY_CONFIG_OPTIONS: &str = "configOptions";
pub const KEY_CURRENT_VALUE: &str = "currentValue";
pub const KEY_MESSAGE_ID: &str = "messageId";
pub const KEY_AVAILABLE_COMMANDS: &str = "availableCommands";
pub const KEY_INPUT_TOKENS: &str = "inputTokens";
pub const KEY_OUTPUT_TOKENS: &str = "outputTokens";
pub const KEY_CACHED_READ_TOKENS: &str = "cachedReadTokens";
pub const KEY_TOTAL_TOKENS: &str = "totalTokens";
pub const KEY_OPTIONS: &str = "options";
pub const KEY_VALUE: &str = "value";
pub const MODEL_PROVIDER_JOINER: char = '-';

/// How long a probed model catalog is reused before `hermes acp` is asked again.
pub const CATALOG_TTL: Duration = Duration::from_secs(300);
/// How long the catalog probe waits for `hermes acp` before it gives up.
pub const CATALOG_PROBE_TIMEOUT: Duration = Duration::from_secs(15);
/// The same wait when Hermes first asks every provider for its models.
pub const CATALOG_REFRESH_TIMEOUT: Duration = Duration::from_secs(60);
/// The provider lists Hermes keeps in its home; `hermes model --refresh` deletes this file too.
pub const MODELS_CACHE_FILE: &str = "provider_models_cache.json";
pub const CATALOG_REFRESH_FAILED: &str = "Hermes did not return its model list";
pub const KEY_NAME: &str = "name";
pub const KEY_ID: &str = "id";
pub const KEY_RESULT: &str = "result";
pub const PROBE_INITIALIZE_ID: u64 = 1;
pub const PROBE_SESSION_ID: u64 = 2;
/// The `type` of an HTTP server in `mcpServers`.
pub const ACP_HTTP_TRANSPORT: &str = "http";
