use super::*;
use crate::gh::with_runner;
use aidp_core::models::process::{ProcessSpec, ScriptedOutput};
use aidp_core::process_runner::{ProcessRunner, ScriptedProcessRunner, SpawnedChild};
use std::sync::Arc;

const NUMBER: u64 = 7;
const REPO: &str = "o/r";
const WORKFLOW: &str = "unity-tests.yml";
const PR_VIEW: &str = r#"{"number":7,"headRefName":"feat/x","headRefOid":"abc"}"#;
const RUNS: &str = r#"[{"databaseId":1,"headSha":"old"},{"databaseId":2,"headSha":"abc"}]"#;
const COMMENTS: &str = r#"[[{"id":1,"body":"<!-- unity-test round=1 -->"},{"id":2,"body":"quoting <!-- unity-test round=1 -->"}]]"#;
const REPORT_FILE: &str = "unity-tests-EditMode.json";
const REPORT_STEM: &str = "unity-tests-EditMode";
const REPORT: &str = "{}";
const AUTH_FAILURE: &str = "HTTP 401: Bad credentials";

/// A `gh` whose run holds the report artifact only; `download` writes its file.
struct FakeGh {
    failing_command: Option<&'static str>,
}

impl ProcessRunner for FakeGh {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        let args: Vec<&str> = spec.args.iter().map(String::as_str).collect();
        let failed = self
            .failing_command
            .is_some_and(|command| args.contains(&command));
        let stdout = match args.as_slice() {
            ["pr", "view", ..] => PR_VIEW,
            ["run", "list", ..] => RUNS,
            ["run", "download", ..] => {
                let flag = args.iter().position(|arg| *arg == FLAG_DIR).unwrap();
                let dir = Path::new(args[flag + 1]);
                std::fs::create_dir_all(dir)?;
                std::fs::write(dir.join(REPORT_FILE), REPORT)?;
                ""
            }
            ["api", path, ..] if path.ends_with("artifacts") => REPORTS_ARTIFACT,
            _ => COMMENTS,
        };
        ScriptedProcessRunner::new()
            .with_output(ScriptedOutput {
                status_code: i32::from(failed),
                stdout: stdout.as_bytes().to_vec(),
                stderr: AUTH_FAILURE.as_bytes().to_vec(),
            })
            .output(spec)
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::other("spawn is not scripted"))
    }
}

fn fetch_with(failing_command: Option<&'static str>) -> Result<PrTestsFetch, IntegrationError> {
    with_runner(Arc::new(FakeGh { failing_command }), || {
        pr_tests(NUMBER, Some(REPO), WORKFLOW)
    })
}

#[test]
fn the_newest_run_its_reports_and_the_test_rounds_are_read() {
    let fetch = fetch_with(None).unwrap();
    assert_eq!(fetch.run.map(|run| run.database_id), Some(2));
    assert_eq!(fetch.reports[REPORT_STEM], REPORT);
    assert_eq!(fetch.logs, None);
    assert_eq!(fetch.test_rounds, 1);
}

#[test]
fn a_gh_failure_is_never_swallowed() {
    for command in ["view", "list", "download", "api"] {
        let error = fetch_with(Some(command)).unwrap_err();
        assert!(
            error.to_string().contains(AUTH_FAILURE),
            "{command}: {error}"
        );
    }
}
