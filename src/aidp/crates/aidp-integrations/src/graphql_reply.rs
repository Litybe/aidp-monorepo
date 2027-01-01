//! What `gh api graphql` answers, read one way.

use crate::models::constants::gh_args::{ERRORS_KEY, ERROR_SEPARATOR, GRAPHQL_FAILED, MESSAGE_KEY};
use serde_json::Value;

/// Why a GraphQL reply cannot be used.
#[derive(Debug, thiserror::Error)]
pub(crate) enum GraphqlReplyError {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("{}: {}", GRAPHQL_FAILED, .0.join(ERROR_SEPARATOR))]
    Refused(Vec<String>),
}

/// The messages of the `errors` of a reply, or of every page of a slurped one.
pub(crate) fn graphql_errors(reply: &Value) -> Vec<String> {
    if let Some(pages) = reply.as_array() {
        return pages.iter().flat_map(graphql_errors).collect();
    }
    reply
        .get(ERRORS_KEY)
        .and_then(Value::as_array)
        .map(|errors| {
            errors
                .iter()
                .map(|error| {
                    error
                        .get(MESSAGE_KEY)
                        .and_then(Value::as_str)
                        .map_or_else(|| error.to_string(), str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The parsed reply, which must carry no `errors`.
pub(crate) fn graphql_reply(text: &str) -> Result<Value, GraphqlReplyError> {
    let reply: Value = serde_json::from_str(text)?;
    let errors = graphql_errors(&reply);
    if errors.is_empty() {
        Ok(reply)
    } else {
        Err(GraphqlReplyError::Refused(errors))
    }
}

#[cfg(test)]
#[path = "../tests/unit/graphql_reply_tests.rs"]
mod tests;
