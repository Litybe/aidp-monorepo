//! Messages of the providers config validation.

pub const BUILTIN_ENTRY_RULE: &str =
    "is a built-in provider: it takes no `runner`, `env` or `env_from`; declare an alias under its own id";
pub const ENV_CONFLICT: &str = "sets the same variable in `env` and `env_from`";
pub const EMPTY_ENV_NAME: &str = "has an empty variable name in `env` or `env_from`";
pub const MISSING_ENV_SOURCE: &str =
    "is not set, or is empty, in the environment of the daemon (named by `env_from`)";

/// The option naming the model provider of a Hermes command.
pub const PROVIDER_FLAG: &str = "--provider";
pub const PROVIDER_FLAG_PREFIX: &str = "--provider=";
