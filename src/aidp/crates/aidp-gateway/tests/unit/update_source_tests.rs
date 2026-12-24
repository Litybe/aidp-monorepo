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
