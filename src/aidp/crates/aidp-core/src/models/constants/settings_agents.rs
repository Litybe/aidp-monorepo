//! Defaults of the `agents:` section of `config.yaml`.

pub const DEFAULT_PR_FIX_MODEL: &str = "sonnet";
pub const DEFAULT_DISTILL_MODEL: &str = "haiku";
pub const DEFAULT_DISTILL_TIMEOUT_SECONDS: u64 = 180;
pub const DEFAULT_HOOK_DEADLINE_SECONDS: u64 = 8;
pub const DEFAULT_EMBEDDING_MODEL: &str = "potion-multilingual-128M";
