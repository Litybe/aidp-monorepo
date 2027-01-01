use super::*;
use aidp_gateway_sessions::changes::parse_ahead_behind;
use aidp_testkit::scripted_runner::ScriptedRunner;

#[test]
fn a_path_with_glob_characters_reaches_git_as_a_literal_file_name() {
    let runner = ScriptedRunner::new();
    let _installed = aidp_core::host_runner::install(runner.runner());
    let cwd = Path::new(".");
    let path = "pages/[id].tsx";

    stage_file(cwd, path).unwrap();
    unstage_file(cwd, path).unwrap();
    revert_file(cwd, path).unwrap();

    assert_eq!(
        runner.argvs(),
        [
            vec!["--literal-pathspecs", "add", "--", path],
            vec!["--literal-pathspecs", "restore", "--staged", "--", path],
            vec!["--literal-pathspecs", "checkout", "--", path],
        ]
    );
}

#[test]
fn accepts_relative_paths() {
    assert_eq!(validate_rel_path("src/a.rs"), Ok("src/a.rs"));
}

#[test]
fn accepts_a_file_name_holding_two_dots() {
    assert_eq!(validate_rel_path("src/a..b.txt"), Ok("src/a..b.txt"));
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
        ".",
        "./",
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
