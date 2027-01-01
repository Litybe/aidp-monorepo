use std::path::PathBuf;

/// Why `config.yaml` or `routing.yaml` cannot be used. The text carries the cause.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ConfigError {
    #[error("cannot read {}: {cause}", file.display())]
    Read {
        file: PathBuf,
        cause: std::io::Error,
    },
    #[error("invalid {}: {cause}", file.display())]
    Invalid {
        file: PathBuf,
        cause: serde_yaml::Error,
    },
}
