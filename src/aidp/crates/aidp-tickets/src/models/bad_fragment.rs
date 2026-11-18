use serde::Serialize;

/// Raw text of a journal fragment that holds no decodable event, kept in the import report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BadFragment {
    pub line: usize,
    pub text: String,
}
