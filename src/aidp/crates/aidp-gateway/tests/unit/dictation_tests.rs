use super::{open_session, vocabulary};
use crate::models::constants::dictation::{KEY_FILE, MAX_TERMS, VOCABULARY_FILE};
use aidp_gateway_base::models::enums::api_status::ApiStatus;
use aidp_testkit::temp_workspace::TempWorkspace;

const KEY: &str = "stored-key";
const TOKEN: &str = "auth_tokens/one";
const PROJECT: &str = "MonJeu";
const USER_TERM: &str = "Kache";

#[test]
fn a_stored_key_is_exchanged_for_a_token_and_never_returned() {
    let workspace = TempWorkspace::new("dictation-key");
    std::fs::write(workspace.child(KEY_FILE), format!("\u{feff}{KEY}\r\n")).unwrap();
    std::fs::write(workspace.child(VOCABULARY_FILE), USER_TERM).unwrap();
    let session = open_session(&workspace.child(""), &[PROJECT.to_string()], &|key| {
        assert_eq!(key, KEY);
        Ok(TOKEN.to_string())
    })
    .unwrap_or_else(|(_, message)| panic!("{message}"));
    assert_eq!(session.token, TOKEN);
    assert_eq!(&session.vocabulary[..2], [USER_TERM, PROJECT]);
    assert!(!serde_json::to_string(&session).unwrap().contains(KEY));
}

#[test]
fn a_missing_key_is_not_found_and_google_is_not_called() {
    let workspace = TempWorkspace::new("dictation-no-key");
    let outcome = open_session(&workspace.child(""), &[], &|_| {
        panic!("called without a key")
    });
    assert_eq!(
        outcome.err().map(|failure| failure.0),
        Some(ApiStatus::NotFound)
    );
}

#[test]
fn terms_are_trimmed_unique_and_capped() {
    let terms = vocabulary(" Kache \r\n\nkache\naidp\n", &[]);
    assert_eq!(&terms[..2], ["Kache", "aidp"]);
    assert!(!terms.iter().any(|term| term == "AIDP"));
    let many: String = (0..=MAX_TERMS)
        .map(|index| format!("mot{index}\n"))
        .collect();
    assert_eq!(vocabulary(&many, &[]).len(), MAX_TERMS);
}

#[test]
fn a_key_saved_as_utf16_is_read_like_any_other() {
    let workspace = TempWorkspace::new("dictation-utf16");
    let bytes: Vec<u8> = format!("\u{feff}{KEY}\r\n")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    std::fs::write(workspace.child(KEY_FILE), bytes).unwrap();
    let session = open_session(&workspace.child(""), &[], &|key| {
        assert_eq!(key, KEY);
        Ok(TOKEN.to_string())
    })
    .unwrap_or_else(|(_, message)| panic!("{message}"));
    assert_eq!(session.token, TOKEN);
}
