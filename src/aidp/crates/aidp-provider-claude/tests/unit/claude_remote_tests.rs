use super::*;

const URL: &str = "https://claude.ai/code/session_abc";

#[test]
fn extracts_the_claude_url_from_a_line() {
    assert_eq!(
        extract_url(&format!("Open {URL} now")),
        Some(URL.to_string())
    );
    assert_eq!(
        extract_url(&format!("\u{1b}[1m{URL}\u{1b}[0m")),
        Some(URL.to_string())
    );
    assert_eq!(
        extract_url("see https://example.com then https://claude.ai/code/x"),
        Some("https://claude.ai/code/x".to_string())
    );
}

#[test]
fn accepts_a_claude_subdomain() {
    assert_eq!(
        extract_url("https://preview.claude.ai/code/x"),
        Some("https://preview.claude.ai/code/x".to_string())
    );
}

#[test]
fn ignores_lines_without_a_claude_url() {
    assert_eq!(extract_url("https://example.com/a"), None);
    assert_eq!(extract_url("claude.ai without scheme"), None);
    assert_eq!(extract_url("https://example.com/?u=claude.ai"), None);
    assert_eq!(extract_url("https://notclaude.ai/code/x"), None);
    assert_eq!(extract_url("https://claude.ai.example.com/code/x"), None);
    assert_eq!(extract_url("https://claude.ai@example.com/code/x"), None);
}

/// A program path that is absolute on this platform.
const ABSOLUTE_PROGRAM: &str = if cfg!(windows) {
    "C:/opt/bin/claude"
} else {
    "/opt/bin/claude"
};

/// Remote control runs the configured program, or `AIDP_CLAUDE_BIN` when that is set.
#[test]
fn remote_control_runs_the_configured_program() {
    let _env = aidp_testkit::env_guard::EnvGuard::with(&[("AIDP_CLAUDE_BIN", None)]);
    let command = remote_control_command(ABSOLUTE_PROGRAM, "name", ".").unwrap();
    assert_eq!(command.get_program(), ABSOLUTE_PROGRAM);
    drop(_env);
    let bin = std::env::current_exe().unwrap();
    let _env = aidp_testkit::env_guard::EnvGuard::set("AIDP_CLAUDE_BIN", bin.to_str().unwrap());
    let command = remote_control_command(ABSOLUTE_PROGRAM, "name", ".").unwrap();
    assert_eq!(command.get_program(), bin.as_os_str());
}
