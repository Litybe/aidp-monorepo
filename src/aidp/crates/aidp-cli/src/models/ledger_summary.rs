use serde::Serialize;

/// What `aidp cost ledger` prints.
#[derive(Serialize)]
pub struct LedgerSummary {
    pub ledger_path: String,
    pub lines_written: u64,
    pub write_error: Option<String>,
}
