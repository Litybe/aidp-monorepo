use std::path::PathBuf;

/// Why the arguments of a ticket command cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    #[error("failed to read --body-file {}: {cause}", path.display())]
    BodyFile {
        path: PathBuf,
        cause: std::io::Error,
    },
    #[error("failed to read --stdin: {0}")]
    Stdin(std::io::Error),
    #[error("--from-unrouted cannot be combined with a KEY or --service: pass --from-unrouted alone, or a KEY and --service without it")]
    RouteFlagsExclusive,
    #[error("`route` requires either --from-unrouted, or both a KEY and --service")]
    RouteFlagsMissing,
}
