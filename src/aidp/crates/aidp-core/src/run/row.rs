//! The `<stage>#<id>` rows of a run: plan tasks, shards and other sub-sessions.

use crate::models::constants::skills::PLAN_TASK_SEPARATOR;

/// The row name of sub-session `id` of `stage`.
pub fn row_name(stage: &str, id: &str) -> String {
    format!("{stage}{PLAN_TASK_SEPARATOR}{id}")
}

/// `(stage, id)` of a sub-session row; `None` for the row of a stage.
pub fn split_row(row: &str) -> Option<(&str, &str)> {
    row.rsplit_once(PLAN_TASK_SEPARATOR)
}

/// True for the row of `stage` and for the rows of its sub-sessions.
pub fn is_row_of(row: &str, stage: &str) -> bool {
    row.strip_prefix(stage)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(PLAN_TASK_SEPARATOR))
}

#[cfg(test)]
#[path = "../../tests/unit/row_tests.rs"]
mod tests;
