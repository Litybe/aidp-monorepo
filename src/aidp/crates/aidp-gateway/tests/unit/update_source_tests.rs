use super::*;

#[test]
fn safe_archive_entries_pass() {
    assert!(ensure_safe_entries("manifest.json\nbin/\nbin/aidp.exe\nstudio/dist/a.js\n").is_ok());
}

#[test]
fn unsafe_archive_entries_are_refused() {
    for entry in [
        "/etc/x",
        "\\x",
        "../x",
        "bin/../../x",
        "bin\\..\\x",
        "C:/x",
        "bin/C:evil",
    ] {
        assert!(ensure_safe_entries(entry).is_err(), "{entry}");
    }
}

#[test]
fn only_the_missing_release_answer_of_gh_is_typed_as_no_release() {
    let quiet = release_failure(anyhow!("release not found"));
    assert!(quiet.is::<UpdateError>());
    assert_eq!(quiet.to_string(), "no release was found yet");
    let loud = release_failure(anyhow!("HTTP 401: Bad credentials"));
    assert!(!loud.is::<UpdateError>());
    assert_eq!(loud.to_string(), "HTTP 401: Bad credentials");
}
