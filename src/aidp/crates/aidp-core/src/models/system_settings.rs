use crate::models::agents_settings::AgentsSettings;
use crate::models::cache_settings::CacheSettings;
use crate::models::doctor_tuning::DoctorTuning;
use crate::models::gateway_config::GatewayConfig;
use crate::models::memory_settings::MemorySettings;
use crate::models::network_settings::NetworkSettings;
use crate::models::programs_settings::ProgramsSettings;
use serde::{Deserialize, Serialize};

/// Every user-tunable section of `config.yaml` that the crates read through [`crate::settings::current`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemSettings {
    pub programs: ProgramsSettings,
    pub network: NetworkSettings,
    pub gateway: GatewayConfig,
    pub agents: AgentsSettings,
    pub doctor_tuning: DoctorTuning,
    pub memory: MemorySettings,
    pub caches: CacheSettings,
}
