//! A typed error carried through an `anyhow` chain together with its [`ErrorKind`].

use crate::error_kind::{ErrorKind, HasErrorKind};
use std::error::Error;
use std::fmt;

/// Lets the error answers classify a type they cannot name. Display and sources are the inner
/// error's own; reach the inner type with [`CarriedError::downcast_ref`].
#[derive(Debug)]
pub struct CarriedError {
    kind: ErrorKind,
    error: Box<dyn Error + Send + Sync>,
}

impl CarriedError {
    pub fn new<E: Error + HasErrorKind + Send + Sync + 'static>(error: E) -> Self {
        CarriedError {
            kind: error.kind(),
            error: Box::new(error),
        }
    }

    /// The carried error, when it is a `T`.
    pub fn downcast_ref<T: Error + 'static>(&self) -> Option<&T> {
        self.error.downcast_ref::<T>()
    }
}

impl HasErrorKind for CarriedError {
    fn kind(&self) -> ErrorKind {
        self.kind
    }
}

impl fmt::Display for CarriedError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.error, formatter)
    }
}

impl Error for CarriedError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.error.source()
    }
}

#[cfg(test)]
#[path = "../tests/unit/carried_error_tests.rs"]
mod tests;
