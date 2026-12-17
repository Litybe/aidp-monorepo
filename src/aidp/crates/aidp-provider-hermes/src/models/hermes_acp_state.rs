use std::collections::HashMap;
use std::time::Instant;

use aidp_agents::AgentEvent;
use serde_json::Value;

use super::enums::AcpPromptBlock;
use super::hermes_acp_translator::HermesAcpTranslator;

/// What the control, the pump and the startup of one ACP session share, behind one lock.
#[derive(Debug)]
pub struct HermesAcpState {
    pub translator: HermesAcpTranslator,
    pub next_id: u64,
    /// Replies to the requests that are not prompts, kept until their caller takes them.
    pub replies: HashMap<u64, Value>,
    /// The first prompt was sent: later ones carry no persona.
    pub prompted: bool,
    pub cancelled: bool,
    pub closing: bool,
    pub failed: bool,
    pub ended: bool,
    /// The startup is not over: the session start waits for the final model.
    pub handshaking: bool,
    pub held_start: Option<AgentEvent>,
    /// The handshake is over: messages go out at once.
    pub ready: bool,
    /// The prompt blocks of a message sent during the handshake.
    pub queued: Option<Vec<AcpPromptBlock>>,
    /// Hermes announced `promptCapabilities.image` at initialize.
    pub image_prompts: bool,
    /// The model asked for, and the names Hermes may report for it; empty when none was set.
    pub requested_model: Option<String>,
    pub accepted_models: Vec<String>,
    pub last_frame: Instant,
    /// Once stdin is closed, when a process still alive is killed.
    pub close_deadline: Option<Instant>,
    /// The grace ran out and the process was killed.
    pub grace_killed: bool,
}

impl HermesAcpState {
    pub fn new() -> Self {
        Self {
            translator: HermesAcpTranslator::default(),
            next_id: 0,
            replies: HashMap::new(),
            prompted: false,
            cancelled: false,
            closing: false,
            failed: false,
            ended: false,
            handshaking: true,
            held_start: None,
            ready: false,
            queued: None,
            image_prompts: false,
            requested_model: None,
            accepted_models: Vec::new(),
            last_frame: Instant::now(),
            close_deadline: None,
            grace_killed: false,
        }
    }
}

impl Default for HermesAcpState {
    fn default() -> Self {
        Self::new()
    }
}
