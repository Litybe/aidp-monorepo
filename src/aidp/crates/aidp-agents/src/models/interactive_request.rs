/// What to open in an interactive terminal: a new session, or the one `session_id` names when `resume`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InteractiveRequest {
    pub cwd: String,
    pub session_id: Option<String>,
    pub resume: bool,
    pub extra_args: Vec<String>,
}
