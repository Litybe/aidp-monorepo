use std::sync::{Arc, Mutex};

use crate::models::claude_question_state::ClaudeQuestionState;

/// The questions awaiting an answer.
pub type QuestionCell = Arc<Mutex<Vec<ClaudeQuestionState>>>;
