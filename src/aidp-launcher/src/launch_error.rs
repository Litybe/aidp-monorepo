/// Why a service did not start.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("{0}")]
    Command(#[from] std::io::Error),
    #[error("{program}: {source}")]
    Spawn {
        program: String,
        source: std::io::Error,
    },
    #[error("open handle: {0}")]
    OpenHandle(#[source] std::io::Error),
    #[error("job object unavailable")]
    JobUnavailable,
    #[error("AssignProcessToJobObject failed")]
    Assign,
    #[error("resume failed: {0}")]
    Resume(#[source] std::io::Error),
    #[error("token file {path}: {source}")]
    Token {
        path: String,
        source: std::io::Error,
    },
    #[error("web_cmd is empty")]
    EmptyWebCmd,
}
