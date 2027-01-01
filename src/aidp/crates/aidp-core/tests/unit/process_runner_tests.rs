use super::*;

#[test]
fn scripted_runner_output_returns_canned_bytes() {
    let runner = ScriptedProcessRunner::new().with_output(ScriptedOutput {
        status_code: 0,
        stdout: b"hello".to_vec(),
        stderr: Vec::new(),
    });
    let out = runner.output(&ProcessSpec::new("anything")).unwrap();
    assert_eq!(out.stdout, b"hello");
    assert!(out.status.success());
}

#[test]
fn scripted_runner_spawn_replays_stdout_on_the_fake_child() {
    let runner = ScriptedProcessRunner::new().with_spawn_stdout(b"line1\nline2\n".to_vec());
    let mut child = runner.spawn(&ProcessSpec::new("claude")).unwrap();
    let mut reader = child.take_stdout().expect("stdout must be present");
    let mut buf = String::new();
    reader.read_to_string(&mut buf).unwrap();
    assert_eq!(buf, "line1\nline2\n");
    assert_eq!(child.wait().unwrap(), 0);
}

#[test]
fn process_spec_builder_accumulates_args() {
    let spec = ProcessSpec::new("git").arg("status").arg("--porcelain");
    assert_eq!(spec.args, vec!["status", "--porcelain"]);
}

fn custom_programs() -> crate::models::programs_settings::ProgramsSettings {
    crate::models::programs_settings::ProgramsSettings {
        git: "/opt/git".to_string(),
        gh: "gh-x".to_string(),
        powershell: "pwsh".to_string(),
    }
}

#[test]
fn configured_maps_known_names_and_leaves_others() {
    let p = custom_programs();
    assert_eq!(crate::program::configured("git", &p), "/opt/git");
    assert_eq!(crate::program::configured("gh", &p), "gh-x");
    assert_eq!(crate::program::configured("powershell", &p), "pwsh");
    assert_eq!(crate::program::configured("powershell.exe", &p), "pwsh");
    assert_eq!(crate::program::configured("claude", &p), "claude");
    assert_eq!(
        crate::program::configured("/usr/bin/git", &p),
        "/usr/bin/git"
    );
}

#[test]
fn configured_keeps_original_spelling_for_default_settings() {
    let p = crate::models::programs_settings::ProgramsSettings::default();
    assert_eq!(
        crate::program::configured("powershell.exe", &p),
        "powershell.exe"
    );
    assert_eq!(crate::program::configured("git", &p), "git");
    assert_eq!(crate::program::configured("gh", &p), "gh");
}

#[test]
fn the_system_runner_starts_nothing_from_a_test() {
    let spec = ProcessSpec::new("git").arg("--version");
    let runner = crate::host_runner::current();
    let refused = runner.output(&spec).unwrap_err().to_string();
    assert!(refused.starts_with(LAUNCH_IN_TEST_REFUSED), "{refused}");
    assert!(runner.spawn(&spec).is_err());
}

struct Child(Vec<std::io::Result<Option<i32>>>);

impl SpawnedChild for Child {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }
    fn take_stdin(&mut self) -> Option<Box<dyn std::io::Write + Send>> {
        None
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        Ok(0)
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        self.0.remove(0)
    }
    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn slot(polls: Vec<std::io::Result<Option<i32>>>) -> Mutex<Option<Box<dyn SpawnedChild>>> {
    Mutex::new(Some(Box::new(Child(polls))))
}

#[test]
fn wait_for_child_returns_the_exit_code_and_empties_the_slot() {
    let running = slot(vec![Ok(None), Ok(Some(7))]);
    assert_eq!(wait_for_child(&running), Some(7));
    assert!(lock(&running).is_none());
}

#[test]
fn wait_for_child_is_none_for_an_empty_slot_or_a_failed_poll() {
    assert_eq!(wait_for_child(&Mutex::new(None)), None);
    let failing = slot(vec![Err(std::io::Error::other("poll"))]);
    assert_eq!(wait_for_child(&failing), None);
}

#[test]
fn a_line_that_is_not_utf8_does_not_end_the_reading() {
    let mut lines = Vec::new();
    for_each_line(&b"one\r\nbad \xff\n\nlast"[..], |line| {
        lines.push(line.to_string());
        std::ops::ControlFlow::Continue(())
    });
    assert_eq!(lines, ["one", "bad \u{fffd}", "", "last"]);
}

#[test]
fn a_break_stops_the_reading() {
    let mut seen = 0;
    for_each_line(&b"a\nb\n"[..], |_| {
        seen += 1;
        std::ops::ControlFlow::Break(())
    });
    assert_eq!(seen, 1);
}
