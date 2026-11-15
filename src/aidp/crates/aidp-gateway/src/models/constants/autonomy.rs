//! Constants of the autonomous retry of a blocked stage.

pub const NO_OPTION_CHOICE: &str = "the most prudent and easiest to undo option";
pub const RETRY_HEADING: &str = "\n\n## Autonomous retry\n\n";
pub const RETRY_INTRO: &str = "Your previous reply was blocked. This run is autonomous: nobody answers. Continue the stage and do not return `blocked`.\n";
pub const ANSWER_LINE_SEPARATOR: &str = " -> ";
pub const ANSWER_FIELD_SEPARATOR: &str = " ";
pub const ANSWER_LINE_PREFIX: &str = "- ";
pub const BLOCKED_TWICE_EXPLANATION: &str =
    ": the agent replied \"blocked\" again after one automatic retry with auto-chosen answers";
pub const BLOCKED_FIRST_REPLY_LABEL: &str = ". First reply: ";
pub const BLOCKED_SECOND_REPLY_LABEL: &str = ". Agent summary: ";
pub const BLOCKED_QUESTIONS_LABEL: &str = ". Open questions: ";
pub const BLOCKED_QUESTION_SEPARATOR: &str = "; ";
