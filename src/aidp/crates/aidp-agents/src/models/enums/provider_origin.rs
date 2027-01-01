use std::fmt;

use serde::Serialize;

/// Where a provider id came from during resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderOrigin {
    Stage,
    TemplateSettings,
    LaunchOverride,
    ConfigDefault,
}

impl fmt::Display for ProviderOrigin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Stage => "stage",
            Self::TemplateSettings => "template settings",
            Self::LaunchOverride => "launch override",
            Self::ConfigDefault => "config default",
        };
        formatter.write_str(label)
    }
}
