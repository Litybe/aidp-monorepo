use super::*;
use crate::note_vault::NoteVault;

#[test]
fn a_refused_input_is_invalid_not_a_configuration_fault() {
    assert_eq!(MemoryError::Invalid("x".into()).kind(), ErrorKind::Invalid);
}

#[test]
fn a_parse_failure_keeps_its_text_and_its_cause() {
    let error = crate::eval::parse_cases("- query: [").unwrap_err();
    assert!(error.to_string().starts_with("invalid eval cases: "));
    assert!(matches!(error, MemoryError::Malformed { .. }));
    assert!(std::error::Error::source(&error).is_none());
    assert_eq!(error.kind(), ErrorKind::Invalid);
}

#[test]
fn a_note_that_cannot_be_read_is_not_reported_as_absent() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("folder.md")).unwrap();
    let vault = NoteVault::new(dir.path(), "Mini", "2026-01-01");
    let error = vault.read("folder.md").unwrap_err();
    assert!(matches!(error, MemoryError::Unreadable { .. }), "{error}");
    assert!(matches!(
        vault.read("missing.md"),
        Err(MemoryError::NotFound(_))
    ));
}
