use crate::models::enums::unknown_policy::UnknownPolicy;
use serde::{Deserialize, Serialize};

/// `budget.unknown_policy` as the config file spells it; an unknown word is written back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum UnknownPolicySetting {
    Known(UnknownPolicy),
    Other(String),
}

impl UnknownPolicySetting {
    pub fn as_str(&self) -> &str {
        match self {
            UnknownPolicySetting::Known(policy) => policy.as_str(),
            UnknownPolicySetting::Other(text) => text,
        }
    }

    /// The behaviour applied: an unknown word is conservative.
    pub fn policy(&self) -> UnknownPolicy {
        match self {
            UnknownPolicySetting::Known(policy) => *policy,
            UnknownPolicySetting::Other(_) => UnknownPolicy::Conservative,
        }
    }
}

impl From<String> for UnknownPolicySetting {
    fn from(text: String) -> Self {
        match UnknownPolicy::from_label(&text) {
            Some(policy) => UnknownPolicySetting::Known(policy),
            None => UnknownPolicySetting::Other(text),
        }
    }
}

impl From<UnknownPolicySetting> for String {
    fn from(setting: UnknownPolicySetting) -> Self {
        setting.as_str().to_string()
    }
}
