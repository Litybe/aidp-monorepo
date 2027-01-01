use crate::models::enums::scope_mode::ScopeMode;

pub const SCOPE_JSON_FILE: &str = "scope.json";
pub const MODE_STAGE_DIR_ONLY: &str = ScopeMode::StageDirOnly.as_str();
pub const MODE_TESTS: &str = ScopeMode::Tests.as_str();
pub const MODE_REPO_WIDE: &str = ScopeMode::RepoWide.as_str();
pub const MODE_CUSTOM: &str = ScopeMode::Custom.as_str();
pub const TESTS_DIR: &str = "tests";
pub const DOCS_DIR: &str = "docs";
pub const JS_TESTS_DIR: &str = "__tests__";
pub const FIELD_ALLOWED: &str = "allowed";
pub const FIELD_DENIED: &str = "denied";
pub const NO_RULES_REASON: &str = "no scope rules were available to check this path against";
