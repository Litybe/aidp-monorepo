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
fn ignores_lines_without_a_claude_url() {
    assert_eq!(extract_url("https://example.com/a"), None);
    assert_eq!(extract_url("claude.ai without scheme"), None);
}
