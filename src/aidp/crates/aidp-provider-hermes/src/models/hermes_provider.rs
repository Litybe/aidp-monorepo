use aidp_provider_stdio::models::cli_provider::CliProvider;

use crate::hermes_catalog::{probe_acp, AcpProbe};

/// Runs the Hermes CLI through an injected `ProcessRunner` under one configured provider id.
pub type HermesProvider = CliProvider<HermesCli>;

/// What the Hermes provider holds beyond the shared launch: how its model catalog is read.
pub struct HermesCli {
    pub(crate) probe: AcpProbe,
}

impl Default for HermesCli {
    fn default() -> Self {
        Self { probe: probe_acp }
    }
}
