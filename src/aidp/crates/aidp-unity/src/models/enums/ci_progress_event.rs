use crate::models::enums::CiTestStatus;
use crate::models::CiListedTest;
use serde::{Deserialize, Serialize};

/// One line of a progress file; `at` is in epoch milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum CiProgressEvent {
    RunStarted {
        at: i64,
        tests: Vec<CiListedTest>,
    },
    TestStarted {
        at: i64,
        name: String,
    },
    TestFinished {
        at: i64,
        name: String,
        status: CiTestStatus,
        seconds: f64,
        #[serde(default)]
        message: Option<String>,
        #[serde(default)]
        stack: Option<String>,
    },
    RunFinished {
        at: i64,
    },
}
