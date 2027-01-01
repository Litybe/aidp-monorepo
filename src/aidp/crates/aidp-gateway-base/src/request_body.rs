//! Reading the JSON body of a request.

use crate::models::api_error::ApiError;
use crate::models::enums::api_status::ApiStatus;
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

/// As [`parse_body`] for an optional object: `null` is the default, any other non-object a 400.
pub fn parse_body_or_default<T: DeserializeOwned + Default>(body: Value) -> Result<T, ApiError> {
    match body {
        Value::Null => Ok(T::default()),
        Value::Object(_) => parse_body(body),
        _ => Err(invalid_body("expected a JSON object")),
    }
}

#[cfg(test)]
#[path = "../tests/unit/request_body_tests.rs"]
mod tests;
