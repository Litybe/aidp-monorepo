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

/// Without the fix `gh_command` ignores `programs.gh` and targets the `gh` found on `PATH`.
#[test]
fn gh_command_targets_the_configured_program() {
    let workspace = TempWorkspace::new("ghcfg");
    let fake = workspace.path().join("my-gh");
    std::fs::write(&fake, "").unwrap();
    let mut settings = aidp_core::models::system_settings::SystemSettings::default();
    settings.programs.gh = fake.to_string_lossy().to_string();
    aidp_core::settings::install(settings);
    let command = gh_command().unwrap();
    aidp_core::settings::install(Default::default());
    assert_eq!(command.get_program(), fake.as_os_str());
}
