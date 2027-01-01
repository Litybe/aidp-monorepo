//! The arguments of `gh api graphql`: one document and its variables.

use crate::models::constants::gh_args::{
    API_COMMAND, GRAPHQL_COMMAND, PAGINATE_FLAG, SLURP_FLAG, STRING_FIELD_FLAG, TYPED_FIELD_FLAG,
};
use std::fmt::Display;

const QUERY: &str = "query";

pub(crate) struct GraphqlArgs(Vec<String>);

impl GraphqlArgs {
    pub fn new(query: &str) -> Self {
        Self(vec![API_COMMAND.to_string(), GRAPHQL_COMMAND.to_string()]).string(QUERY, query)
    }

    /// Every page of the document's cursor, as one JSON array.
    pub fn paginated(mut self) -> Self {
        self.0
            .extend([PAGINATE_FLAG, SLURP_FLAG].map(str::to_string));
        self
    }

    /// A variable sent as a string.
    pub fn string(mut self, name: &str, value: &str) -> Self {
        self.0.push(STRING_FIELD_FLAG.to_string());
        self.0.push(format!("{name}={value}"));
        self
    }

    /// A variable `gh` types from its text, so that a number arrives as `Int`.
    pub fn typed(mut self, name: &str, value: impl Display) -> Self {
        self.0.push(TYPED_FIELD_FLAG.to_string());
        self.0.push(format!("{name}={value}"));
        self
    }

    pub fn into_vec(self) -> Vec<String> {
        self.0
    }
}

#[cfg(test)]
#[path = "../tests/unit/graphql_args_tests.rs"]
mod tests;
