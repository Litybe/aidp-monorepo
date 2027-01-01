use super::*;
use aidp_core::models::process::{ProcessSpec, ScriptedOutput};
use aidp_core::process_runner::{ProcessRunner, ScriptedProcessRunner, SpawnedChild};
use aidp_testkit::TempWorkspace;
use std::sync::{Arc, Mutex};

/// Verifies `--body-file` is passed, `--body` is not, and the temp file's content
/// is byte-for-byte identical to the supplied body while the runner executes.
#[test]
fn pr_create_passes_body_file_not_body_arg() {
    let body = "line one\nligne deux — café\n";
    let recorded_args: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let recorded_body: Arc<Mutex<Option<Vec<u8>>>> = Arc::new(Mutex::new(None));

    struct BodyCaptureRunner {
        args: Arc<Mutex<Vec<String>>>,
        body: Arc<Mutex<Option<Vec<u8>>>>,
    }

    impl ProcessRunner for BodyCaptureRunner {
        fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
            *self.args.lock().unwrap() = spec.args.clone();
            if let Some(pos) = spec.args.iter().position(|arg| arg == "--body-file") {
                if let Some(path) = spec.args.get(pos + 1) {
                    *self.body.lock().unwrap() = Some(std::fs::read(path)?);
                }
            }
            ScriptedProcessRunner::new()
                .with_output(ScriptedOutput {
                    status_code: 0,
                    stdout: b"https://example.invalid/pr/1\n".to_vec(),
                    stderr: Vec::new(),
                })
                .output(spec)
        }

        fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
            Err(std::io::Error::other("spawn is not scripted"))
        }
    }

    let runner: Arc<dyn ProcessRunner> = Arc::new(BodyCaptureRunner {
        args: Arc::clone(&recorded_args),
        body: Arc::clone(&recorded_body),
    });

    let url = with_runner(runner, || pr_create("a title", body, None))
        .expect("pr_create should succeed against the fake gh");
    assert_eq!(url, "https://example.invalid/pr/1");

    let argv = recorded_args.lock().unwrap().clone();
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
struct FixedGh(i32, &'static str, &'static str);

impl ProcessRunner for FixedGh {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        ScriptedProcessRunner::new()
            .with_output(ScriptedOutput {
                status_code: self.0,
                stdout: self.1.as_bytes().to_vec(),
                stderr: self.2.as_bytes().to_vec(),
            })
            .output(spec)
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::other("spawn is not scripted"))
    }
}

fn checks_from(runner: FixedGh) -> anyhow::Result<Value> {
    with_runner(Arc::new(runner), || pr_checks(None, None))
}

#[test]
fn pr_checks_reads_json_of_a_failing_exit() {
    let checks = checks_from(FixedGh(GH_FAILURE_EXIT, CHECKS_FAILED, "")).unwrap();
    assert_eq!(checks["conclusion"], "failure");
}

#[test]
fn pr_checks_reports_a_gh_failure() {
    let error = checks_from(FixedGh(GH_FAILURE_EXIT, "", AUTH_FAILURE)).unwrap_err();
    assert!(error.to_string().contains(AUTH_FAILURE), "{error}");
}

#[test]
fn pr_checks_without_any_check_is_empty() {
    let checks = checks_from(FixedGh(GH_FAILURE_EXIT, "", NO_CHECKS)).unwrap();
    assert_eq!(checks["total"], 0);
}

#[test]
fn watch_stops_at_the_first_failure_and_times_out_while_pending() {
    let watch = |stdout| {
        with_runner(Arc::new(FixedGh(GH_FAILURE_EXIT, stdout, "")), || {
            pr_checks_watch(None, None, Duration::ZERO, Duration::ZERO)
        })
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

const PR_VIEW_VERB: &str = "view";
const PR_VIEW_REPLY: &str = r#"{"number":7}"#;
const TWO_THREAD_PAGES: &str = r#"[
{"data":{"viewer":{"login":"me"},"repository":{"pullRequest":{"reviewThreads":{"pageInfo":{"hasNextPage":true,"endCursor":"c"},"nodes":[{"id":"T1"}]}}}}},
{"data":{"viewer":{"login":"me"},"repository":{"pullRequest":{"reviewThreads":{"pageInfo":{"hasNextPage":false,"endCursor":null},"nodes":[{"id":"T101"}]}}}}}
]"#;

/// Answers `pr view`, then the review threads as two slurped pages.
struct PagedThreadsGh;

impl ProcessRunner for PagedThreadsGh {
    fn output(&self, spec: &ProcessSpec) -> std::io::Result<std::process::Output> {
        let reply = if spec.args.iter().any(|arg| arg == PR_VIEW_VERB) {
            PR_VIEW_REPLY
        } else {
            TWO_THREAD_PAGES
        };
        FixedGh(0, reply, "").output(spec)
    }

    fn spawn(&self, _spec: &ProcessSpec) -> std::io::Result<Box<dyn SpawnedChild>> {
        Err(std::io::Error::other("spawn is not scripted"))
    }
}

#[test]
fn review_threads_of_every_page_are_listed() {
    let listed = with_runner(Arc::new(PagedThreadsGh), || {
        pr_review_threads(Some("7"), Some("o/r"), true)
    })
    .unwrap();
    assert_eq!(listed["total"], 2);
    assert_eq!(listed["threads"][1]["thread_id"], "T101");
}
