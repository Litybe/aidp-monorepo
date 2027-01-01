use super::CarriedError;
use crate::error_kind::{ErrorKind, HasErrorKind};
use std::error::Error;
use std::fmt;
use std::io;

#[derive(Debug)]
struct Wrapper(io::Error);

impl fmt::Display for Wrapper {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("outer")
    }
}

impl Error for Wrapper {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}

impl HasErrorKind for Wrapper {
    fn kind(&self) -> ErrorKind {
        ErrorKind::Conflict
    }
}

#[test]
fn carries_kind_text_and_source_of_the_inner_error() {
    let carried = CarriedError::new(Wrapper(io::Error::other("inner")));
    assert_eq!(carried.kind(), ErrorKind::Conflict);
    assert_eq!(carried.to_string(), "outer");
    assert_eq!(
        carried.source().map(ToString::to_string),
        Some("inner".into())
    );
    assert!(carried.downcast_ref::<Wrapper>().is_some());
    assert!(carried.downcast_ref::<io::Error>().is_none());
}
