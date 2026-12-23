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
