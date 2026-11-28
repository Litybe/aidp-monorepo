use std::time::Duration;

/// One non-interactive text completion: the prompt in, the reply text out.
#[derive(Debug, Clone)]
pub struct CompletionRequest {
    pub prompt: String,
    pub model: String,
    /// Directory the provider runs in; it may leave its own files there.
    pub work_dir: String,
    pub env: Vec<(String, String)>,
    pub timeout: Duration,
}
