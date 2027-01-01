use crate::plan::Serialization;
use std::collections::BTreeSet;

/// The orderings inserted between tasks writing the same file.
pub(crate) struct WriteConflicts {
    /// Declared and inserted edges together: what execution order is computed over.
    pub(crate) effective_edges: Vec<BTreeSet<usize>>,
    /// Inserted edges only.
    pub(crate) mutex_edges: Vec<BTreeSet<usize>>,
    pub(crate) serializations: Vec<Serialization>,
}
