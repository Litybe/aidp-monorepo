//! Why a database could not be brought to the schema of this binary.

/// Failure of [`run_migrations`](crate::migrations::run_migrations).
#[derive(Debug, thiserror::Error)]
pub enum MigrationError {
    #[error("the state database is at schema version {current} but this binary knows {known}: upgrade aidp")]
    Newer { current: usize, known: usize },
    #[error("applying state migration {version}")]
    Script {
        version: usize,
        #[source]
        source: rusqlite::Error,
    },
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}
