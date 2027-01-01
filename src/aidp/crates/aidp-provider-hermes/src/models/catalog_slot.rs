use std::time::Instant;

use super::AcpCatalog;

/// The last probe of one program and environment.
#[derive(Default)]
pub struct CatalogSlot {
    /// When `catalog` was stored; `None` while the first probe runs.
    pub probed_at: Option<Instant>,
    pub catalog: Option<AcpCatalog>,
    pub probing: bool,
}
