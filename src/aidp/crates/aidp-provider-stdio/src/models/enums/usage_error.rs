/// Why a `usage` command gave no usable end; what it had printed is kept.
#[derive(Debug)]
pub enum UsageError {
    Launch(std::io::Error),
    TimedOut { stdout: String },
    Failed { stdout: String },
}
