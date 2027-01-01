use super::*;
use aidp_core::models::process::ScriptedOutput;
use aidp_testkit::scripted_runner::ScriptedRunner;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::sync::{Arc, Mutex};

/// Verifies `--body-file` is passed, `--body` is not, and the temp file's content
/// is byte-for-byte identical to the supplied body while the runner executes.
#[test]
fn pr_create_passes_body_file_not_body_arg() {
    let body = "line one\nligne deux — café\n";
    let recorded_body: Arc<Mutex<Option<Vec<u8>>>> = Arc::default();
    let captured = Arc::clone(&recorded_body);
    let gh = ScriptedRunner::new().answering(move |spec| {
        if let Some(pos) = spec.args.iter().position(|arg| arg == "--body-file") {
            if let Some(path) = spec.args.get(pos + 1) {
                *captured.lock().unwrap() = Some(std::fs::read(path)?);
            }
        }
        Ok(ScriptedOutput {
            stdout: b"https://example.invalid/pr/1\n".to_vec(),
            ..ScriptedOutput::default()
        })
    });
    let runner = gh.runner();

    let url = with_runner(runner, || pr_create("a title", body, None))
        .expect("pr_create should succeed against the fake gh");
    assert_eq!(url, "https://example.invalid/pr/1");

    let argv = gh.argvs().pop().expect("one gh call");
    assert!(
        argv.iter().any(|arg| arg == "--body-file"),
        "argv missing --body-file: {argv:?}"
    );
    assert!(
        !argv.iter().any(|arg| arg == "--body"),
        "argv should not carry a bare --body flag: {argv:?}"
    );
    assert_eq!(
        recorded_body.lock().unwrap().as_deref(),
        Some(body.as_bytes()),
        "temp body file did not match the supplied body byte for byte"
    );
}

const CHECKS_PENDING: &str = r#"[{"name":"build","bucket":"pending"}]"#;
const CHECKS_FAILED: &str =
    r#"[{"name":"build","bucket":"fail"},{"name":"test","bucket":"pending"}]"#;
const GH_FAILURE_EXIT: i32 = 1;
const AUTH_FAILURE: &str = "HTTP 401: Bad credentials";
const NO_CHECKS: &str = "no checks reported on the 'feat/x' branch";

/// Answers every call with the same exit code, stdout and stderr.
fn fixed_gh(exit_code: i32, stdout: &str, stderr: &str) -> ScriptedRunner {
    let gh = ScriptedRunner::new();
    gh.add("", exit_code, stdout, stderr);
    gh
}

fn checks_from(runner: ScriptedRunner) -> anyhow::Result<Value> {
    let checks = with_runner(Arc::new(runner), || pr_checks(None, None))?;
    Ok(serde_json::to_value(checks)?)
}

#[test]
fn pr_checks_reads_json_of_a_failing_exit() {
    let checks = checks_from(fixed_gh(GH_FAILURE_EXIT, CHECKS_FAILED, "")).unwrap();
    assert_eq!(checks["conclusion"], "failure");
}

#[test]
fn pr_checks_reports_a_gh_failure() {
    let error = checks_from(fixed_gh(GH_FAILURE_EXIT, "", AUTH_FAILURE)).unwrap_err();
    assert!(error.to_string().contains(AUTH_FAILURE), "{error}");
}

#[test]
fn pr_checks_without_any_check_is_empty() {
    let checks = checks_from(fixed_gh(GH_FAILURE_EXIT, "", NO_CHECKS)).unwrap();
    assert_eq!(checks["total"], 0);
}

#[test]
fn watch_stops_at_the_first_failure_and_times_out_while_pending() {
    let watch = |stdout| {
        with_runner(Arc::new(fixed_gh(GH_FAILURE_EXIT, stdout, "")), || {
            pr_checks_watch(None, None, Duration::ZERO, Duration::ZERO)
        })
        .map(|checks| serde_json::to_value(checks).unwrap())
    };
    assert_eq!(watch(CHECKS_FAILED).unwrap()["conclusion"], "failure");
    let error = watch(CHECKS_PENDING).unwrap_err();
    assert!(error.to_string().contains(WATCH_TIMEOUT), "{error}");
}

/// `programs.gh` wins over the `gh` found on `PATH`.
#[test]
fn gh_resolves_to_the_configured_program() {
    let workspace = TempWorkspace::new("ghcfg");
    let fake = workspace.path().join("my-gh");
    std::fs::write(&fake, "").unwrap();
    let mut settings = aidp_core::models::system_settings::SystemSettings::default();
    settings.programs.gh = fake.to_string_lossy().to_string();
    aidp_core::settings::install(settings);
    let program = resolve_program_for_run(GH_PROGRAM, GH_NOT_FOUND).unwrap();
    aidp_core::settings::install(Default::default());
    assert_eq!(program, fake.to_string_lossy());
}

const PR_VIEW_COMMAND: &str = "pr view";
const PR_VIEW_REPLY: &str = r#"{"number":7}"#;
const TWO_THREAD_PAGES: &str = r#"[
{"data":{"viewer":{"login":"me"},"repository":{"pullRequest":{"reviewThreads":{"pageInfo":{"hasNextPage":true,"endCursor":"c"},"nodes":[{"id":"T1"}]}}}}},
{"data":{"viewer":{"login":"me"},"repository":{"pullRequest":{"reviewThreads":{"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[{"id":"T101"}]}}}}}
]"#;

#[test]
fn review_threads_of_every_page_are_listed() {
    let gh = ScriptedRunner::new()
        .rule(PR_VIEW_COMMAND, 0, PR_VIEW_REPLY)
        .with_default_stdout(TWO_THREAD_PAGES);
    let listed = with_runner(gh.runner(), || {
        pr_review_threads(Some("7"), Some("o/r"), true)
    })
    .unwrap();
    let listed = serde_json::to_value(listed).unwrap();
    assert_eq!(listed["total"], 2);
    assert_eq!(listed["threads"][1]["thread_id"], "T101");
}

const UNREADABLE_THREAD_PAGE: &str = r#"{"data":{"viewer":{"login":"me"},"repository":{"pullRequest":{"reviewThreads":{"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[{"id":"T1","line":"ten"}]}}}}}"#;

#[test]
fn an_unreadable_thread_fails_the_listing() {
    let gh = ScriptedRunner::new()
        .rule(PR_VIEW_COMMAND, 0, PR_VIEW_REPLY)
        .with_default_stdout(UNREADABLE_THREAD_PAGE);
    let error = with_runner(gh.runner(), || {
        pr_review_threads(Some("7"), Some("o/r"), true)
    })
    .unwrap_err();
    assert!(error.to_string().contains("invalid type"), "{error}");
}

#[test]
fn pr_resolve_reports_a_gh_failure_and_keeps_a_missing_pr() {
    let resolve = |stderr| {
        with_runner(Arc::new(fixed_gh(GH_FAILURE_EXIT, "", stderr)), || {
            pr_resolve_or_missing(Some("7"), Some("o/r"))
        })
    };
    let error = resolve(AUTH_FAILURE).unwrap_err();
    assert!(error.to_string().contains(AUTH_FAILURE), "{error}");
    for missing in [
        "no pull requests found for branch \"x\"",
        "GraphQL: Could not resolve to a PullRequest with the number of 7.",
    ] {
        assert_eq!(resolve(missing).unwrap()["found"], false);
    }
}

#[test]
fn a_resolved_pr_keeps_its_wire_keys() {
    let found = with_runner(Arc::new(fixed_gh(0, PR_VIEW_REPLY, "")), || {
        pr_resolve_or_missing(Some("7"), Some("o/r"))
    })
    .unwrap();
    assert_eq!(
        found.to_string(),
        r#"{"base_ref":null,"head_ref":null,"head_sha":null,"is_draft":null,"mergeable":null,"number":7,"repo":"o/r","state":null,"title":null,"url":null}"#
    );
}
