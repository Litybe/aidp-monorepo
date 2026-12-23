use super::*;

const OTHER_PROGRAM: &str = "gh";

#[test]
fn claude_lives_until_killed_and_another_program_is_refused() {
    let runner = HeldAgentRunner::default();
    let mut child = runner.spawn(&ProcessSpec::new(CLAUDE_PROGRAM)).unwrap();
    assert_eq!(child.try_wait().unwrap(), None);
    child.kill().unwrap();
    assert_eq!(child.try_wait().unwrap(), Some(0));
    assert!(runner.spawn(&ProcessSpec::new(OTHER_PROGRAM)).is_err());
}
