//! Constants of the merged session list.

pub const STUDIO_CHAT: &str = "studio-chat";
pub const ORIGIN_EXTERNAL: &str = "external";
pub const DEFAULT_PROVIDER: &str = "claude";
pub const QUERY_ORIGIN: &str = "origin";
pub const DEFAULT_LIMIT: usize = 30;
/// Days without activity after which a chat its CLI does not know, or a workflow session of no known ticket, is old; the default of Hermes.
pub const ARCHIVE_IDLE_DAYS: i64 = 3;
