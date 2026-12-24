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

#[test]
fn a_stalled_stdin_breaks_when_the_child_is_killed() {
    let runner = HeldAgentRunner::default();
    runner.stall_next_stdin();
    let mut child = runner.spawn(&ProcessSpec::new(CLAUDE_PROGRAM)).unwrap();
    let mut stdin = child.take_stdin().unwrap();
    assert_eq!(runner.alive(), 1);
    child.kill().unwrap();
    let error = stdin.write_all(b"x").unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::BrokenPipe);
    assert_eq!((runner.alive(), runner.stalled_writes()), (0, 1));
}
