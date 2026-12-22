use crate::models::constants::cow::{ACTION_HYDRATED, ACTION_KEPT};
use serde::{Deserialize, Serialize};

/// Action performed by copy-on-write hydration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CowHydrateAction {
    Hydrated,
    Kept,
}

impl CowHydrateAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            CowHydrateAction::Hydrated => ACTION_HYDRATED,
            CowHydrateAction::Kept => ACTION_KEPT,
        }
    }
}
