use crate::error::UnityError;
use crate::models::constants::cli_values::{ARG_MODE, MODE_BATCH, MODE_EDITOR};
use std::str::FromStr;

/// How the tests run: a Unity process in batchmode, or the editor already open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TestMode {
    Batch,
    Editor,
}

impl TestMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            TestMode::Batch => MODE_BATCH,
            TestMode::Editor => MODE_EDITOR,
        }
    }
}

impl FromStr for TestMode {
    type Err = UnityError;

    fn from_str(value: &str) -> Result<Self, UnityError> {
        match value {
            MODE_BATCH => Ok(TestMode::Batch),
            MODE_EDITOR => Ok(TestMode::Editor),
            other => Err(UnityError::InvalidValue {
                name: ARG_MODE,
                value: other.to_string(),
            }),
        }
    }
}
