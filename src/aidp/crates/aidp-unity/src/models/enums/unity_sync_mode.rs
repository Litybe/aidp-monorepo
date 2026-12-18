use crate::error::UnityError;
use crate::models::constants::sync::{ARG_SYNC_MODE, MODE_CHECKOUT, MODE_RESTORE};
use serde::{Serialize, Serializer};
use std::str::FromStr;

/// What the sync does: put the checkout on a ref, or give it back to the base branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitySyncMode {
    Checkout,
    Restore,
}

impl UnitySyncMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            UnitySyncMode::Checkout => MODE_CHECKOUT,
            UnitySyncMode::Restore => MODE_RESTORE,
        }
    }
}

impl FromStr for UnitySyncMode {
    type Err = UnityError;

    fn from_str(value: &str) -> Result<Self, UnityError> {
        match value {
            MODE_CHECKOUT => Ok(UnitySyncMode::Checkout),
            MODE_RESTORE => Ok(UnitySyncMode::Restore),
            other => Err(UnityError::InvalidValue {
                name: ARG_SYNC_MODE,
                value: other.to_string(),
            }),
        }
    }
}

impl Serialize for UnitySyncMode {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}
