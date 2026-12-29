use std::collections::BTreeSet;
use std::path::PathBuf;

/// Where flow definitions come from and what the validator may assume.
#[derive(Clone, Default)]
pub struct FlowEngineConfig {
    /// Directories holding `<flow>.yaml`, searched in order.
    pub flow_dirs: Vec<PathBuf>,
    /// Pipeline templates a `pipeline` step may name; `None` when the catalog is unreadable.
    pub pipeline_templates: Option<BTreeSet<String>>,
}
