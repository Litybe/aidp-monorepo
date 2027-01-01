use std::collections::VecDeque;

use aidp_gateway_base::models::pending_question::PendingQuestion;

/// The questions of a live session that wait behind the one the user sees.
#[derive(Default)]
pub struct QuestionQueue {
    /// Whether the shown question was asked by the running turn, so a later one waits for it.
    pub asked_this_turn: bool,
    /// Each waiting question with the tool call of the subagent that asked it.
    pub waiting: VecDeque<(PendingQuestion, Option<String>)>,
}
