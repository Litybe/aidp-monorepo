//! What a `gemini` launch is made of: argv, prompt and process description.

use aidp_agents::models::agent_spec::AgentSpec;
use aidp_provider_stdio::models::constants::child_process::STREAM_JSON;

use crate::models::constants::gemini_launch::{
    APPROVAL_MODE_FLAG, DIRECTORY_SEPARATOR, INCLUDE_DIRECTORIES_FLAG, MODEL_FLAG, RESUME_FLAG,
};
use crate::models::enums::gemini_approval_mode::GeminiApprovalMode;

/// The `gemini` argv of `spec`: the entry's fixed arguments, then the flags of the launch. `resume`
/// is the provider session to continue.
pub fn gemini_args(spec: &AgentSpec, fixed_args: &[String], resume: Option<&str>) -> Vec<String> {
    let mut args = fixed_args.to_vec();
    args.extend([
        "--output-format".to_string(),
        STREAM_JSON.to_string(),
        APPROVAL_MODE_FLAG.to_string(),
        GeminiApprovalMode::for_permission_mode(spec.permission_mode)
            .as_str()
            .to_string(),
    ]);
    if let Some(model) = spec.model.as_deref().filter(|model| !model.is_empty()) {
        args.extend([MODEL_FLAG.to_string(), model.to_string()]);
    }
    if let Some(resume) = resume.filter(|id| !id.is_empty()) {
        args.extend([RESUME_FLAG.to_string(), resume.to_string()]);
    }
    if !spec.add_dirs.is_empty() {
        let directories: Vec<String> = spec
            .add_dirs
            .iter()
            .map(|directory| directory.to_string_lossy().to_string())
            .collect();
        args.extend([
            INCLUDE_DIRECTORIES_FLAG.to_string(),
            directories.join(DIRECTORY_SEPARATOR),
        ]);
    }
    args
}

#[cfg(test)]
#[path = "../tests/unit/gemini_launch_tests.rs"]
mod tests;
