//! Subcommands and flags of the `gh` program shared across crates.

pub const API_COMMAND: &str = "api";
pub const GRAPHQL_COMMAND: &str = "graphql";
pub const ERRORS_KEY: &str = "errors";
pub const MESSAGE_KEY: &str = "message";
pub const GRAPHQL_FAILED: &str = "GitHub refused the request";
pub const ERROR_SEPARATOR: &str = "; ";
pub const VIEW_COMMAND: &str = "view";

pub const BODY_FILE_FLAG: &str = "--body-file";
pub const BRANCH_FLAG: &str = "--branch";
pub const HEADER_FLAG: &str = "-H";
pub const INPUT_FLAG: &str = "--input";
pub const JQ_FLAG: &str = "--jq";
pub const JSON_FLAG: &str = "--json";
pub const METHOD_FLAG: &str = "-X";
pub const PAGINATE_FLAG: &str = "--paginate";
pub const REF_FLAG: &str = "--ref";
pub const REPO_FLAG: &str = "--repo";
pub const SLURP_FLAG: &str = "--slurp";
pub const STRING_FIELD_FLAG: &str = "-f";
pub const TYPED_FIELD_FLAG: &str = "-F";
pub const WORKFLOW_FLAG: &str = "--workflow";

pub const REPOS_SEGMENT: &str = "repos";
