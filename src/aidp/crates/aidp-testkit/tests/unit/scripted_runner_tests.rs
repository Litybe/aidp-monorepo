use std::io::{Read, Write};

use aidp_core::models::process::{ProcessSpec, ScriptedOutput};
use aidp_core::process_runner::ProcessRunner;

use super::*;

fn answer(runner: &ScriptedRunner, args: &[&str]) -> (Option<i32>, String, String) {
    let output = runner
        .output(&ProcessSpec::new("gh").args(args.iter().copied()))
        .unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn reply(code: i32, stdout: &str, stderr: &str) -> (Option<i32>, String, String) {
    (Some(code), stdout.to_string(), stderr.to_string())
}

#[test]
fn the_first_matching_rule_answers_then_the_queue_then_the_default() {
    let runner = ScriptedRunner::new()
        .rule("pr view", 3, "first")
        .rule("pr", 0, "second")
        .replies(["queued"])
        .with_default_stdout("default");
    assert_eq!(answer(&runner, &["pr", "view"]), reply(3, "first", ""));
    assert_eq!(answer(&runner, &["api"]), reply(0, "queued", ""));
    assert_eq!(answer(&runner, &["api"]), reply(0, "default", ""));
    assert_eq!(runner.calls(), ["pr view", "api", "api"]);
    assert_eq!(runner.argvs()[0], ["pr", "view"]);
}

#[test]
fn a_strict_runner_refuses_an_unmatched_call_and_fail_keeps_stderr() {
    let runner = ScriptedRunner::new().fail("api", "HTTP 404").strict();
    assert_eq!(answer(&runner, &["api"]), reply(1, "", "HTTP 404"));
    assert_eq!(answer(&runner, &["pr"]), reply(1, "", UNSCRIPTED_CALL));
}

#[test]
fn a_closure_replaces_the_rules_and_the_input_file_is_kept() {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), "body").unwrap();
    let runner = ScriptedRunner::new().rule("api", 0, "rule").answering(|_| {
        Ok(ScriptedOutput {
            stdout: b"closure".to_vec(),
            ..ScriptedOutput::default()
        })
    });
    let path = file.path().to_string_lossy().into_owned();
    assert_eq!(
        answer(&runner, &["api", INPUT_FLAG, &path]),
        reply(0, "closure", "")
    );
    assert_eq!(runner.inputs(), ["body"]);
}

#[test]
fn spawn_is_refused_unless_scripted_and_records_what_the_child_is_given() {
    let spec = ProcessSpec::new("claude");
    assert!(ScriptedRunner::new().spawn(&spec).is_err());
    let runner = ScriptedRunner::new().spawning("out").exiting(2);
    let mut child = runner.spawn(&spec).unwrap();
    child.take_stdin().unwrap().write_all(b"prompt").unwrap();
    let mut stdout = String::new();
    child
        .take_stdout()
        .unwrap()
        .read_to_string(&mut stdout)
        .unwrap();
    assert_eq!((stdout.as_str(), child.wait().unwrap()), ("out", 2));
    assert_eq!(runner.written(), "prompt");
    runner.output(&ProcessSpec::new("git")).unwrap();
    assert_eq!(runner.specs().len(), 2);
    assert_eq!(runner.spawns().len(), 1);
    assert_eq!(runner.spawns()[0].program, "claude");
}

#[test]
fn a_spawn_only_runner_neither_answers_nor_records_output_calls() {
    let runner = ScriptedRunner::spawn_only("out");
    assert!(runner.output(&ProcessSpec::new("git")).is_err());
    assert!(runner.specs().is_empty());
    assert!(runner.spawn(&ProcessSpec::new("claude")).is_ok());
    assert_eq!(runner.specs().len(), 1);
}
