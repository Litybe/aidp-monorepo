//! Every `gh`/`git` invocation in `gh.rs` routes through the injected `ProcessRunner`.

use aidp_core::models::process::{ProcessSpec, ScriptedOutput};
use aidp_core::process_runner::{ProcessRunner, ScriptedProcessRunner, SpawnedChild};
use std::sync::{Arc, Mutex};

const PR_TITLE: &str = "t";
const PR_BODY: &str = "b";
const PR_NUMBER: &str = "1";

#[derive(Default)]
struct RecordingRunner {
    calls: Mutex<Vec<Vec<String>>>,
}

impl RecordingRunner {
    fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().expect("recording runner lock").clone()
    }
}

impl ProcessRunner for RecordingRunner {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        self.calls
            .lock()
            .expect("recording runner lock")
            .push(spec.args.clone());
        ScriptedProcessRunner::new()
            .with_output(ScriptedOutput {
                status_code: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
            .output(spec)
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::other("spawn is not scripted"))
    }
}

#[test]
fn gh_verbs_spawn_through_resolve_program() {
    let runner = Arc::new(RecordingRunner::default());
    let port: Arc<dyn ProcessRunner> = Arc::clone(&runner) as Arc<dyn ProcessRunner>;

    aidp_integrations::gh::with_runner(port, || {
        aidp_integrations::gh::pr_create(PR_TITLE, PR_BODY, None)
            .expect("pr_create through the runner must succeed");
        aidp_integrations::gh::pr_view(PR_NUMBER)
            .expect("pr_view through the runner must succeed");
        aidp_integrations::gh::pr_diff(PR_NUMBER)
            .expect("pr_diff through the runner must succeed");
    });

    let calls = runner.calls();
    assert_eq!(
        calls.len(),
        3,
        "expected exactly 3 recorded invocations, got {calls:?}"
    );
    assert!(
        calls[0].starts_with(&["pr".to_string(), "create".to_string()]),
        "unexpected: {:?}",
        calls[0]
    );
    assert!(
        calls[1].starts_with(&["pr".to_string(), "view".to_string(), "1".to_string()]),
        "unexpected: {:?}",
        calls[1]
    );
    assert!(
        calls[2].starts_with(&["pr".to_string(), "diff".to_string(), "1".to_string()]),
        "unexpected: {:?}",
        calls[2]
    );
}
