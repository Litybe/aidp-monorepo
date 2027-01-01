pub use crate::models::enums::{ExitStatus, ALL};
pub use crate::models::TypedExit;

use crate::models::enums::run_error::RunError;
use crate::models::enums::scope_error::ScopeError;
use crate::models::enums::HasErrorKind;

/// Walks an [`anyhow::Error`]'s cause chain and returns the [`ExitStatus`] the
/// first classifiable cause maps to, or `None` when nothing downcasts.
pub fn classify_core(e: &anyhow::Error) -> Option<ExitStatus> {
    for cause in e.chain() {
        if let Some(typed) = cause.downcast_ref::<TypedExit>() {
            return Some(typed.status);
        }
        if let Some(err) = cause.downcast_ref::<RunError>() {
            return Some(ExitStatus::from_kind(err.kind()));
        }
        if let Some(err) = cause.downcast_ref::<ScopeError>() {
            return Some(ExitStatus::from_kind(err.kind()));
        }
    }
    None
}

#[cfg(test)]
#[path = "../tests/unit/classify_core_tests.rs"]
mod classify_core_tests;
