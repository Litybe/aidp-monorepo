use crate::models::constants::settings_memory::{
    DEFAULT_WEIGHT_BIBLE, DEFAULT_WEIGHT_CODE, DEFAULT_WEIGHT_DOC, DEFAULT_WEIGHT_KNOWLEDGE,
    DEFAULT_WEIGHT_MEMORY, DEFAULT_WEIGHT_TICKET,
};
use crate::settings::weight;
use serde::{Deserialize, Serialize};

/// `memory.source_weights`: score multiplier per source of a memory hit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SourceWeights {
    pub memory: f64,
    pub bible: f64,
    pub doc: f64,
    pub code: f64,
    pub knowledge: f64,
    pub ticket: f64,
}

impl SourceWeights {
    /// A copy with every weight inside its range.
    pub fn clamped(&self) -> SourceWeights {
        SourceWeights {
            memory: weight(self.memory),
            bible: weight(self.bible),
            doc: weight(self.doc),
            code: weight(self.code),
            knowledge: weight(self.knowledge),
            ticket: weight(self.ticket),
        }
    }
}

impl Default for SourceWeights {
    fn default() -> Self {
        SourceWeights {
            memory: DEFAULT_WEIGHT_MEMORY,
            bible: DEFAULT_WEIGHT_BIBLE,
            doc: DEFAULT_WEIGHT_DOC,
            code: DEFAULT_WEIGHT_CODE,
            knowledge: DEFAULT_WEIGHT_KNOWLEDGE,
            ticket: DEFAULT_WEIGHT_TICKET,
        }
    }
}
