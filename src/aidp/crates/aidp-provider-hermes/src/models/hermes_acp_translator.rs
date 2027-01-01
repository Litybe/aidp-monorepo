use aidp_agents::models::json_rpc_response::JsonRpcResponse;
use std::collections::HashMap;

use serde_json::Value;

use crate::models::constants::hermes_acp::{
    ACTION_ACCEPT, ACTION_CANCEL, METHOD_SESSION_LOAD, OUTCOME_CANCELLED, OUTCOME_SELECTED,
};
use crate::models::enums::AcpAgentRequest;
use crate::models::{
    AcpElicitationAnswer, AcpElicitationResult, AcpOutcome, AcpOutcomeResult, PendingClarify,
    PendingClarifyBatch, PendingPermission,
};

/// Turns the JSON-RPC frames of one `hermes acp` process into neutral agent events.
#[derive(Debug, Default)]
pub struct HermesAcpTranslator {
    pub(crate) pending_methods: HashMap<u64, String>,
    pub(crate) prompt_id: Option<u64>,
    /// Prompts sent while `prompt_id` runs: Hermes folds them into that turn and replies at once.
    pub(crate) joined_prompts: Vec<u64>,
    pub(crate) session_id: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) model_choices: Vec<String>,
    pub(crate) start_error: Option<String>,
    pub(crate) commands_sent: bool,
    pub(crate) message_id: Option<String>,
    pub(crate) message_text: String,
    pub(crate) agent_requests: Vec<AcpAgentRequest>,
    pub(crate) clarifies: Vec<PendingClarify>,
    pub(crate) clarify_batch: Option<PendingClarifyBatch>,
    pub(crate) permissions: Vec<PendingPermission>,
    /// Relay `session/request_permission` to the host instead of accepting it.
    pub ask_permissions: bool,
}

impl HermesAcpTranslator {
    /// The id of the prompt request waiting for its reply.
    pub fn prompt_id(&self) -> Option<u64> {
        self.prompt_id
    }

    pub fn prompt_in_flight(&self) -> bool {
        self.prompt_id.is_some()
    }

    /// The model the session really runs, without its provider prefix.
    pub fn model(&self) -> Option<&str> {
        self.model.as_deref()
    }

    /// The values of the model picker Hermes announced.
    pub fn model_choices(&self) -> &[String] {
        &self.model_choices
    }

    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    /// The message of the first failed `session/new` or `session/load`.
    pub fn start_error(&self) -> Option<&str> {
        self.start_error.as_deref()
    }

    /// The requests of the viewer received since the last call.
    pub fn take_agent_requests(&mut self) -> Vec<AcpAgentRequest> {
        std::mem::take(&mut self.agent_requests)
    }

    pub(crate) fn loading(&self) -> bool {
        self.pending_methods
            .values()
            .any(|method| method == METHOD_SESSION_LOAD)
    }

    /// Gives up the prompt in flight: its late reply is ignored.
    pub(crate) fn abandon_prompt(&mut self) {
        for id in self
            .prompt_id
            .take()
            .into_iter()
            .chain(self.joined_prompts.drain(..))
        {
            self.pending_methods.remove(&id);
        }
        self.reset_turn();
    }

    /// Forgets a request that could not be written.
    pub(crate) fn forget(&mut self, id: u64) {
        self.pending_methods.remove(&id);
        self.joined_prompts.retain(|joined| *joined != id);
        if self.prompt_id == Some(id) {
            self.abandon_prompt();
        }
    }

    /// Drops any pending multi-question clarify batch so later questions never reuse stale answers.
    pub(crate) fn clear_clarify_batch(&mut self) {
        self.clarify_batch = None;
    }

    pub(crate) fn reset_turn(&mut self) {
        self.message_id = None;
        self.message_text.clear();
        self.clarify_batch = None;
    }
}

/// The reply selecting `option_id` for the viewer request `id`.
pub fn selected_reply(id: &Value, option_id: &str) -> serde_json::Result<Value> {
    let result = AcpOutcomeResult {
        outcome: AcpOutcome {
            outcome: OUTCOME_SELECTED,
            option_id: Some(option_id.to_string()),
        },
    };
    serde_json::to_value(JsonRpcResponse::result(id.clone(), result))
}

/// The reply cancelling the viewer permission request `id`.
pub fn cancelled_reply(id: &Value) -> serde_json::Result<Value> {
    let result = AcpOutcomeResult {
        outcome: AcpOutcome {
            outcome: OUTCOME_CANCELLED,
            option_id: None,
        },
    };
    serde_json::to_value(JsonRpcResponse::result(id.clone(), result))
}

/// The reply to an elicitation `id`: `answer` accepted, or a cancel when there is none.
pub fn elicitation_reply(id: &Value, answer: Option<Value>) -> serde_json::Result<Value> {
    let result = AcpElicitationResult {
        action: if answer.is_some() {
            ACTION_ACCEPT
        } else {
            ACTION_CANCEL
        },
        content: answer.map(|answer| AcpElicitationAnswer { answer }),
    };
    serde_json::to_value(JsonRpcResponse::result(id.clone(), result))
}
