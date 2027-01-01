//! Request bodies where a missing or mistyped field takes its default instead of a refusal.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Reads `body` as `T`; a body that is not an object reads as empty.
pub(crate) fn lenient_body<T: DeserializeOwned + Default>(body: &Value) -> T {
    body.is_object()
        .then(|| T::deserialize(body).ok())
        .flatten()
        .unwrap_or_default()
}

/// For `deserialize_with`: a mistyped field takes its default.
pub(crate) fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + Default,
{
    Ok(T::deserialize(Value::deserialize(deserializer)?).unwrap_or_default())
}

#[cfg(test)]
#[path = "../tests/unit/lenient_body_tests.rs"]
mod tests;
