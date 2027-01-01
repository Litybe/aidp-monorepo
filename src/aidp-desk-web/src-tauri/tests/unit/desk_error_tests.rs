use super::DeskError;
use crate::term::remote::refusal;

#[test]
fn a_command_error_reaches_studio_as_its_message() {
    let error = DeskError::Daemon("déjà ouvert".into());
    assert_eq!(serde_json::to_string(&error).unwrap(), r#""déjà ouvert""#);
}

#[test]
fn a_daemon_refusal_carries_its_own_words() {
    let response = ureq::Response::new(409, "Conflict", r#"{"error":"x"}"#).unwrap();
    let error = refusal(409, response);
    assert!(matches!(error, DeskError::Daemon(ref message) if message == "x"));
}
