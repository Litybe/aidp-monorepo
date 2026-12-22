use std::collections::HashMap;

use super::PendingClarifyQuestion;

/// A multi-question `clarify` call grouped into one card until its sequential elicitations finish.
#[derive(Debug, Clone)]
pub struct PendingClarifyBatch {
    pub tool_call_id: String,
    pub questions: Vec<PendingClarifyQuestion>,
    pub active: bool,
    pub answers: HashMap<String, Vec<String>>,
}
