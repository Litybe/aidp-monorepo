use super::*;

#[test]
fn only_a_refused_value_is_invalid() {
    let value = || "x".to_string();
    let invalid = UnityError::InvalidValue {
        name: "path",
        value: value(),
    };
    assert_eq!(invalid.kind(), ErrorKind::Invalid);
    let missing = UnityError::MissingResult {
        path: PathBuf::from("EditMode.xml"),
    };
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    let refused = UnityError::CowRefused { reason: value() };
    assert_eq!(refused.kind(), ErrorKind::Conflict);
    let timeout = UnityError::Timeout { seconds: 1 };
    assert_eq!(timeout.kind(), ErrorKind::Upstream);
    let unreadable = UnityError::Unreadable {
        path: PathBuf::from("a.json"),
        reason: value(),
    };
    assert_eq!(unreadable.kind(), ErrorKind::Io);
}
