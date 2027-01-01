use crate::models::enums::mcp_config_error::McpConfigError;
use crate::models::mcp_configuration_registry::McpConfigurationRegistry;
use aidp_agents::models::constants::mcp::INVALID_CONFIGURATION;
use aidp_agents::models::mcp_configuration::McpConfiguration;
use aidp_gateway_base::models::constants::mcp_configuration::MAX_ID_BYTES;
use aidp_util::carried_error::CarriedError;
use aidp_util::sync::lock;
use std::sync::Arc;

impl McpConfigurationRegistry {
    /// Replaces one named configuration atomically without changing existing launch snapshots.
    pub fn upsert(
        &self,
        configuration_id: String,
        configuration: McpConfiguration,
    ) -> anyhow::Result<()> {
        let valid_id = !configuration_id.is_empty()
            && configuration_id.len() <= MAX_ID_BYTES
            && configuration_id.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
            });
        if !valid_id {
            return Err(CarriedError::new(McpConfigError::InvalidId).into());
        }
        configuration.validate().map_err(|error| {
            CarriedError::new(McpConfigError::InvalidConfiguration(
                error
                    .config_message()
                    .unwrap_or_else(|| INVALID_CONFIGURATION.to_string()),
            ))
        })?;
        lock(&self.configurations).insert(configuration_id, Arc::new(configuration));
        Ok(())
    }

    /// Resolves a supplied reference or refuses it without exposing configuration values.
    pub fn resolve(
        &self,
        configuration_id: Option<&str>,
    ) -> anyhow::Result<Option<Arc<McpConfiguration>>> {
        configuration_id
            .map(|configuration_id| {
                lock(&self.configurations)
                    .get(configuration_id)
                    .cloned()
                    .ok_or_else(|| CarriedError::new(McpConfigError::UnknownReference).into())
            })
            .transpose()
    }
}

#[cfg(test)]
#[path = "../tests/unit/mcp_configurations_tests.rs"]
mod tests;
