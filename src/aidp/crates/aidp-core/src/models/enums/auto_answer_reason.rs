use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// Why an autonomous run picked the answer it gave to a question.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum AutoAnswerReason {
        Recommended = "recommended",
        FirstOption = "first-option",
        NoOption = "no-option",
    }
}
