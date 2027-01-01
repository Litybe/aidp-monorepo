use super::{is_secret_name, mask};

#[test]
fn every_occurrence_is_masked_and_an_empty_secret_masks_nothing() {
    assert_eq!(mask("a key b key", "key"), "a <redacted> b <redacted>");
    assert_eq!(mask("abc", ""), "abc");
}

#[test]
fn a_name_is_secret_when_it_holds_token_key_secret_or_password_in_any_case() {
    for name in [
        "ANTHROPIC_AUTH_TOKEN",
        "anthropic_api_key",
        "Client_Secret",
        "DB_PASSWORD",
        "MYTOKENX",
        "GIT_AUTH_HEADER",
        "AWS_CREDENTIALS",
        "SESSION_COOKIE",
        "GITHUB_PAT",
        "DB_PASS",
    ] {
        assert!(is_secret_name(name), "{name} must be secret");
    }
    for name in [
        "ANTHROPIC_BASE_URL",
        "GOOGLE_GENAI_USE_GCA",
        "HOME",
        "PATH",
        "",
    ] {
        assert!(!is_secret_name(name), "{name} must not be secret");
    }
}
