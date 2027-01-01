use crate::error::UnityError;
use crate::models::constants::cli_values::{
    ARG_PLATFORM, PLATFORM_ALL, PLATFORM_EDIT_MODE, PLATFORM_PLAY_MODE,
};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

/// The Unity test platform; `All` runs `EditMode` then `PlayMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TestPlatform {
    EditMode,
    PlayMode,
    #[serde(rename = "all")]
    All,
}

impl TestPlatform {
    pub const fn as_str(self) -> &'static str {
        match self {
            TestPlatform::EditMode => PLATFORM_EDIT_MODE,
            TestPlatform::PlayMode => PLATFORM_PLAY_MODE,
            TestPlatform::All => PLATFORM_ALL,
        }
    }

    /// The concrete platforms to run, in order.
    pub fn expand(self) -> Vec<TestPlatform> {
        match self {
            TestPlatform::All => vec![TestPlatform::EditMode, TestPlatform::PlayMode],
            single => vec![single],
        }
    }
}

impl FromStr for TestPlatform {
    type Err = UnityError;

    fn from_str(value: &str) -> Result<Self, UnityError> {
        [
            TestPlatform::EditMode,
            TestPlatform::PlayMode,
            TestPlatform::All,
        ]
        .into_iter()
        .find(|platform| platform.as_str().eq_ignore_ascii_case(value))
        .ok_or_else(|| UnityError::InvalidValue {
            name: ARG_PLATFORM,
            value: value.to_string(),
        })
    }
}
