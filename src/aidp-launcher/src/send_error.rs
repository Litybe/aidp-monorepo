/// Why the shutdown request did not get through.
#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error("HTTP {0}")]
    Status(u16),
    #[error("{0}")]
    Transport(#[source] Box<ureq::Error>),
    #[error("daemon_url illisible: {0}")]
    BadUrl(String),
}
