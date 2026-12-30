pub use aidp_util::env::HERMES_HOME_ENV;

pub const LOCAL_APP_DATA_ENV: &str = "LOCALAPPDATA";
pub const HOME_ENV: &str = "HOME";
pub const USER_PROFILE_ENV: &str = "USERPROFILE";
pub const HERMES_DIR: &str = "hermes";
pub const HERMES_HIDDEN_DIR: &str = ".hermes";
pub const STATE_DB_FILE: &str = "state.db";
pub const FREE_BILLING_PROVIDER: &str = "freellm";
pub const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);
pub const COST_READ_FAILED_MESSAGE: &str =
    "cannot read the Hermes state database: the turn keeps the ACP usage and no cost";
pub const ARCHIVE_READ_FAILED_MESSAGE: &str =
    "cannot read the Hermes state database: its archived sessions are unknown";
pub const SESSION_ARCHIVED_QUERY: &str = "SELECT archived FROM sessions WHERE id = ?1";
pub const PRICE_EFFORT_SUFFIXES: [&str; 3] = ["-low", "-medium", "-high"];
pub const SESSION_TREE_QUERY: &str = "WITH RECURSIVE tree(id) AS (\
    SELECT ?1 UNION SELECT sessions.id FROM sessions JOIN tree ON sessions.parent_session_id = tree.id) \
    SELECT COALESCE(model, ''), COALESCE(billing_provider, ''), \
    COALESCE(input_tokens, 0), COALESCE(output_tokens, 0), COALESCE(cache_read_tokens, 0), \
    COALESCE(cache_write_tokens, 0), COALESCE(estimated_cost_usd, 0.0) \
    FROM sessions WHERE id IN (SELECT id FROM tree)";
pub const SUBAGENT_USAGES_QUERY: &str = "SELECT id, COALESCE(model, ''), COALESCE(billing_provider, ''), \
    started_at, COALESCE(input_tokens, 0), COALESCE(output_tokens, 0), \
    COALESCE(cache_read_tokens, 0), COALESCE(cache_write_tokens, 0), COALESCE(estimated_cost_usd, 0.0) \
    FROM sessions WHERE parent_session_id = ?1 ORDER BY started_at ASC, id ASC";
