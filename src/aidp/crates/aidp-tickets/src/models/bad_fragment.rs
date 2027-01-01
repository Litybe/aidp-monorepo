use serde::{Deserialize, Serialize};

/// Raw text of a journal fragment that holds no decodable event, kept in the import report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BadFragment {
    pub line: usize,
    pub text: String,
}
