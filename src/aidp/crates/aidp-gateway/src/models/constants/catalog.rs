pub use crate::models::constants::http_status::{STATUS_CREATED, STATUS_OK};

pub const CATALOG_PREFIX: &str = "/api/catalog";
pub const TEMPLATES: &str = aidp_util::names::TEMPLATES_DIR;
pub const FLOWS: &str = "flows";
pub const VALIDATE: &str = "validate";
pub const YAML_EXTENSION: &str = "yaml";
pub const YML_EXTENSION: &str = "yml";
pub const TEMPLATE_LABEL: &str = "template";
pub const FLOW_LABEL: &str = "flow";
pub const ID_REQUIRED: &str = "id is required";
pub const ID_MISMATCH: &str = "document id must match its catalogue identifier";
pub const INVALID_BODY: &str = "content must be a YAML string";
pub const OUTSIDE_ROOT: &str = "catalogue path escapes the configured skill directory";
pub const SKILL_UNAVAILABLE: &str = "catalogue unavailable: configure AIDP_SKILL_ROOT";
pub const FILE_TOO_LARGE: &str = "catalogue document exceeds the pipeline byte limit";
pub const MAX_COLLECTION_FILES: usize = 256;
pub const MAX_COLLECTION_BYTES: usize = 4 * 1024 * 1024;
pub const COLLECTION_TOO_LARGE: &str = "catalogue collection exceeds its file or byte limit";
