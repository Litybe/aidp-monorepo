/// What to open in an interactive terminal: a new session, or the one `session_id` names when `resume`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InteractiveRequest {
    pub cwd: String,
    pub session_id: Option<String>,
    pub resume: bool,
    pub extra_args: Vec<String>,
    /// The model the session opens on, as the provider's catalog names it; none keeps the CLI's default.
    pub model: Option<String>,
    /// The effort for that model, one the catalog lists for it; none keeps the default.
    pub effort: Option<String>,
}
