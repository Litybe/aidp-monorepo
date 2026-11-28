use super::*;

#[test]
fn claude_program_uses_the_override_only_when_not_blank() {
    assert_eq!(claude_program(None), "claude");
    assert_eq!(claude_program(Some("")), "claude");
    assert_eq!(claude_program(Some("  \t ")), "claude");
    assert_eq!(claude_program(Some(" /opt/bin/claude ")), "/opt/bin/claude");
}
