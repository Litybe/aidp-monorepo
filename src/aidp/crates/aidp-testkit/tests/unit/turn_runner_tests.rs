use super::*;

#[test]
fn turns_are_played_in_order_with_their_stdin_and_arguments() {
    let runner = TurnRunner::new(vec![Turn::new("out", 3), Turn::hanging()]);
    let spec = ProcessSpec {
        args: vec!["--resume".to_string()],
        ..ProcessSpec::default()
    };
    let mut first = runner.spawn(&spec).unwrap();
    first.take_stdin().unwrap().write_all(b"prompt").unwrap();
    assert_eq!(first.try_wait().unwrap(), Some(3));
    assert_eq!(runner.stdin_of(0), "prompt");
    assert_eq!(runner.args_of(0), ["--resume"]);
    let mut second = runner.spawn(&spec).unwrap();
    assert_eq!(second.try_wait().unwrap(), None);
    second.kill().unwrap();
    assert_eq!(second.try_wait().unwrap(), Some(KILLED_CODE));
    assert_eq!(runner.kills.load(Ordering::SeqCst), 1);
    assert_eq!(runner.reaped.load(Ordering::SeqCst), 1);
}

#[test]
fn a_refused_spawn_gives_its_message_and_records_nothing() {
    let runner = TurnRunner {
        refuse_spawn: Some("cannot start"),
        ..TurnRunner::default()
    };
    let error = runner.spawn(&ProcessSpec::default()).err().unwrap();
    assert_eq!(error.to_string(), "cannot start");
    assert!(runner.specs.lock().unwrap().is_empty());
}
