//! What a `antigravity` launch is made of: argv, prompt and process description.

use aidp_agents::AgentSpec;
use aidp_provider_stdio::models::constants::child_process::STREAM_JSON;

use serde::Serialize;

use crate::models::constants::antigravity_launch::{
    ADD_DIR_FLAG, CONVERSATION_FLAG, DISABLE_SLASH_COMMANDS_FLAG, INPUT_FORMAT_FLAG, MODEL_FLAG,
    OUTPUT_FORMAT_FLAG, PROMPT_FROM_STDIN_FLAG, SKIP_PERMISSIONS_FLAG, USER_EVENT,
};

/// The `agy` argv of `spec`: the entry's fixed arguments, then the flags of the launch, always
/// autonomous, and `-p=` last so the prompt comes from stdin. `resume` is the conversation to continue.
pub fn antigravity_args(
    spec: &AgentSpec,
    fixed_args: &[String],
    resume: Option<&str>,
) -> Vec<String> {
    let mut args = fixed_args.to_vec();
    args.extend([
        INPUT_FORMAT_FLAG.to_string(),
        STREAM_JSON.to_string(),
        OUTPUT_FORMAT_FLAG.to_string(),
        STREAM_JSON.to_string(),
        DISABLE_SLASH_COMMANDS_FLAG.to_string(),
        SKIP_PERMISSIONS_FLAG.to_string(),
    ]);
    if let Some(model) = spec.model.as_deref().filter(|model| !model.is_empty()) {
        args.extend([MODEL_FLAG.to_string(), model.to_string()]);
    }
    if let Some(resume) = resume.filter(|id| !id.is_empty()) {
        args.extend([CONVERSATION_FLAG.to_string(), resume.to_string()]);
    }
    for directory in &spec.add_dirs {
        args.extend([
            ADD_DIR_FLAG.to_string(),
            directory.to_string_lossy().to_string(),
        ]);
    }
    args.push(PROMPT_FROM_STDIN_FLAG.to_string());
    args
}

#[derive(Serialize)]
struct UserMessage<'a> {
    content: &'a str,
}

#[derive(Serialize)]
struct UserEvent<'a> {
    event: &'static str,
    message: UserMessage<'a>,
}

/// The stdin text: one JSON `user` event line with the persona, when there is one, then the message.
pub fn antigravity_prompt(persona: Option<&str>, message: &str) -> String {
    let content = aidp_provider_stdio::launch::prompt(persona, message);
    let event = UserEvent {
        event: USER_EVENT,
        message: UserMessage { content: &content },
    };
    let mut line = serde_json::to_string(&event).unwrap_or_default();
    line.push('\n');
    line
}

#[cfg(test)]
#[path = "../tests/unit/antigravity_launch_tests.rs"]
mod tests;
