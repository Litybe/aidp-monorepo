use std::collections::VecDeque;

use aidp_core::models::process::{ProcessSpec, ScriptedOutput};

/// What a [`crate::scripted_runner::ScriptedRunner`] answers with and what it was asked.
#[derive(Default)]
pub struct ScriptedReplies {
    pub rules: Vec<(String, ScriptedOutput)>,
    pub queued: VecDeque<Vec<u8>>,
    pub default_stdout: Vec<u8>,
    pub strict: bool,
    pub specs: Vec<ProcessSpec>,
    pub inputs: Vec<String>,
}
