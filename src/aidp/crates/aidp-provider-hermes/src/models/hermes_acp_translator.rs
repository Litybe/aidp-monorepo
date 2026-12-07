use std::collections::HashMap;

use serde_json::Value;

use crate::models::constants::hermes_acp::{METHOD_SESSION_LOAD, OUTCOME_SELECTED};
use crate::models::enums::AcpAgentRequest;
use crate::models::{AcpOutcome, AcpOutcomeResult, AcpResponse, PendingClarify};

/// Turns the JSON-RPC frames of one `hermes acp` process into neutral agent events.
#[derive(Debug, Default)]
pub struct HermesAcpTranslator {
    pub(crate) pending_methods: HashMap<u64, String>,
    pub(crate) prompt_id: Option<u64>,
    pub(crate) session_id: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) model_choices: Vec<String>,
    pub(crate) start_error: Option<String>,
    pub(crate) commands_sent: bool,
    pub(crate) message_id: Option<String>,
    pub(crate) message_text: String,
    pub(crate) agent_requests: Vec<AcpAgentRequest>,
    pub(crate) clarifies: Vec<PendingClarify>,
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
        if let Some(id) = self.prompt_id.take() {
            self.pending_methods.remove(&id);
        }
        self.reset_turn();
    }

    pub(crate) fn reset_turn(&mut self) {
        self.message_id = None;
        self.message_text.clear();
    }
}

/// The reply selecting `option_id` for the viewer request `id`.
pub fn selected_reply(id: &Value, option_id: &str) -> Value {
    let result = AcpOutcomeResult {
        outcome: AcpOutcome {
            outcome: OUTCOME_SELECTED,
            option_id: option_id.to_string(),
        },
    };
    serde_json::to_value(AcpResponse::new(id.clone(), result)).unwrap_or(Value::Null)
}
