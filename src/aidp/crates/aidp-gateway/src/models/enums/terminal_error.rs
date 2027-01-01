/// Why a terminal refused input or a new size.
#[derive(Debug)]
pub enum TerminalError {
    NotFound,
    Write(std::io::Error),
    Resize(Box<dyn std::error::Error + Send + Sync>),
}

impl std::fmt::Display for TerminalError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NotFound => "terminal not found",
            Self::Write(_) => "write failed",
            Self::Resize(_) => "resize failed",
        })
    }
}

impl std::error::Error for TerminalError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotFound => None,
            Self::Write(error) => Some(error),
            Self::Resize(error) => Some(error.as_ref()),
        }
    }
}
