use super::*;
use crate::changes::parse_ahead_behind;

#[test]
fn accepts_relative_paths() {
    assert_eq!(validate_rel_path("src/a.rs"), Ok("src/a.rs"));
}

#[test]
fn rejects_unsafe_paths() {
    for bad in [
        "",
        "  ",
        "/etc/passwd",
        "C:/x",
        "../x",
        "a/../b",
        "-rf",
        "a\0b",
    ] {
        assert!(validate_rel_path(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn blank_commit_message_is_rejected() {
    assert!(commit_staged(Path::new("."), "  ").is_err());
}

#[test]
fn parses_ahead_behind() {
    assert_eq!(parse_ahead_behind("2\t5"), Some((2, 5)));
    assert_eq!(parse_ahead_behind("0\t0\n"), Some((0, 0)));
    assert_eq!(parse_ahead_behind(""), None);
    assert_eq!(parse_ahead_behind("x\ty"), None);
    assert_eq!(parse_ahead_behind("1 2 3"), None);
}
