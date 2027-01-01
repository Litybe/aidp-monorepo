//! Loading of the optional `squad` key of `~/.aidp/config.json`.

use crate::models::constants::squad::SQUAD_CONFIG_KEY;
use crate::models::enums::squad_degraded_kind::SquadDegradedKind;
use crate::models::squad_config::SquadConfig;
use crate::models::squad_degraded::SquadDegraded;
use std::path::{Path, PathBuf};

/// Why a squad config that exists cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum SquadConfigError {
    #[error("cannot read the squad config `{}`: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("invalid squad config in `{}`: {source}", path.display())]
    Invalid {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

/// The squad config of the current user; defaults when there is none.
pub fn load_config() -> Result<SquadConfig, SquadConfigError> {
    match aidp_core::vault::config_file() {
        Some(path) => load_config_from(&path),
        None => Ok(SquadConfig::default()),
    }
}

/// [`load_config`] for a caller with no way to report: warns and keeps the defaults.
pub fn load_config_or_warn() -> SquadConfig {
    load_config().unwrap_or_else(|error| {
        tracing::warn!(%error, "default squad config used");
        SquadConfig::default()
    })
}

/// [`load_config`] for an inbox listing: a bad config gives the defaults and a degraded entry.
pub fn load_config_or_degraded() -> (SquadConfig, Option<SquadDegraded>) {
    match load_config() {
        Ok(config) => (config, None),
        Err(error) => (
            SquadConfig::default(),
            Some(SquadDegraded {
                kind: SquadDegradedKind::Config,
                repos: Vec::new(),
                message: error.to_string(),
            }),
        ),
    }
}

/// The squad config stored in `path`; defaults when the file or the key is missing.
pub fn load_config_from(path: &Path) -> Result<SquadConfig, SquadConfigError> {
    let text = match aidp_util::text::read_text_file(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(SquadConfig::default())
        }
        Err(source) => {
            return Err(SquadConfigError::Read {
                path: path.to_path_buf(),
                source,
            })
        }
    };
    let invalid = |source| SquadConfigError::Invalid {
        path: path.to_path_buf(),
        source,
    };
    let mut root: serde_json::Value = serde_json::from_str(&text).map_err(invalid)?;
    match root.get_mut(SQUAD_CONFIG_KEY) {
        Some(value) if !value.is_null() => serde_json::from_value(value.take()).map_err(invalid),
        _ => Ok(SquadConfig::default()),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/config_tests.rs"]
mod tests;
