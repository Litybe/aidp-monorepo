//! Reading the JSON body of a request.

use crate::models::enums::ApiStatus;
use crate::models::ApiError;
use serde::de::DeserializeOwned;
use serde_json::Value;

const INVALID_BODY_PREFIX: &str = "invalid body";

/// The 400 of a body that could not be read.
pub fn invalid_body(reason: impl std::fmt::Display) -> ApiError {
    ApiError::new(
        ApiStatus::BadRequest,
        format!("{INVALID_BODY_PREFIX}: {reason}"),
    )
}

/// `body` as a `T`, or the 400 naming what is wrong with it.
pub fn parse_body<T: DeserializeOwned>(body: Value) -> Result<T, ApiError> {
    serde_json::from_value(body).map_err(invalid_body)
}

#[cfg(test)]
#[path = "../tests/unit/request_body_tests.rs"]
mod tests;
