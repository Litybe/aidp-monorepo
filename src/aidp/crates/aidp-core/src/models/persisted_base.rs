//! The stored text a run state was read from, kept so a later save can merge concurrent writers.

use std::sync::Arc;

/// The `data` column a [`crate::run::RunState`] was loaded from; empty for a state built in memory.
#[derive(Clone, Default)]
pub struct PersistedBase(pub Option<Arc<str>>);

impl std::fmt::Debug for PersistedBase {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(if self.0.is_some() { "loaded" } else { "built" })
    }
}
