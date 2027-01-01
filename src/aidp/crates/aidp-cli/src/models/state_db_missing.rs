use std::path::PathBuf;

/// A command that edits the state database found none in its state directory.
#[derive(Debug)]
pub struct StateDbMissing {
    pub state_dir: PathBuf,
}

impl std::fmt::Display for StateDbMissing {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "no state database in {}: pass --state-dir (or set AIDP_GATEWAY_DIR)",
            self.state_dir.display()
        )
    }
}

impl std::error::Error for StateDbMissing {}
