use thiserror::Error;

/// The rule an MCP configuration breaks: server, field and variable names only, never a value.
#[derive(Debug, Error)]
pub enum McpConfigurationError {
    #[error(
        "server name `{server}` is empty, used twice or not made of letters, digits, `_`, `-`"
    )]
    ServerName { server: String },
    #[error("server `{server}` needs `{field}`")]
    MissingField { server: String, field: &'static str },
    #[error("server `{server}` does not take `{field}` with its transport")]
    UnexpectedField { server: String, field: &'static str },
    #[error("server `{server}`: `url` does not start with http:// or https://")]
    UrlScheme { server: String },
    #[error("server `{server}`: `command` is empty")]
    EmptyCommand { server: String },
    #[error("a `${{` reference is never closed")]
    UnclosedReference,
    #[error("no value for variable(s) {names}")]
    UnknownVariable { names: String },
    #[error("server `{server}`, `{field}`: {cause}")]
    Value {
        server: String,
        field: String,
        cause: Box<McpConfigurationError>,
    },
}
