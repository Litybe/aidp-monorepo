const NO_VAULT_REMEDY: &str = "no vault resolved. Pass --vault <path>, set AIDP_VAULT, or create an Obsidian vault next to your repos (a directory containing .obsidian/).";

/// No vault resolved for a command that cannot work without one.
#[derive(Debug)]
pub struct NoVault;

impl std::fmt::Display for NoVault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(NO_VAULT_REMEDY)
    }
}

impl std::error::Error for NoVault {}
