//! Live end-to-end runs: real agent sessions, real tokens. Skipped unless `AIDP_E2E_LIVE=1`.

use aidp_e2e::{aidp_bin, describe, live, skill_root, LIVE_ENV, SKILL_ROOT_ENV};
use std::path::Path;
use std::process::Command;

const SAMPLE_SERVICE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/benchmark/fixtures/sample-service");
const DEV_EXEMPLE: &str = "dev-exemple";
const PROMPT: &str = "prompt=Add a one-line description of the service at the top of README.md.";
const FEATURE: &str = "feature=e2e-readme-line";
const GIT: &str = "git";
const GIT_IDENTITY: &[&str] = &["-c", "user.name=aidp-e2e", "-c", "user.email=aidp-e2e@localhost"];
const INITIAL_COMMIT: &str = "sample service";
const VAULT_ENV: &str = "AIDP_VAULT";
const VAULT_FLAG: &str = "--vault";
const SCRATCH_VAULT_DIR: &str = "vault";

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn git(dir: &Path, args: &[&str]) {
    let output = Command::new(GIT)
        .current_dir(dir)
        .args(GIT_IDENTITY)
        .args(args)
        .output()
        .expect("run git");
    assert!(output.status.success(), "git {args:?}\n{}", describe(&output));
}

/// `dev-exemple` driven natively in this process, on a fresh copy of the sample service and a
/// scratch vault: the run must end `done`. It needs a signed-in `claude` CLI.
#[test]
fn dev_exemple_runs_end_to_end_with_real_agents() {
    if !live() {
        eprintln!("skipped: set {LIVE_ENV}=1 to run the live tests");
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let repo = scratch.path().join("sample-service");
    copy_dir(Path::new(SAMPLE_SERVICE), &repo);
    git(&repo, &["init", "--quiet"]);
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "--quiet", "-m", INITIAL_COMMIT]);
    let vault = scratch.path().join(SCRATCH_VAULT_DIR);
    std::fs::create_dir_all(&vault).unwrap();
    let output = Command::new(aidp_bin())
        .current_dir(&repo)
        .env(SKILL_ROOT_ENV, skill_root())
        .env(VAULT_ENV, &vault)
        .args(["run", "exec", DEV_EXEMPLE, "--foreground", "--workspace-root"])
        .arg(&repo)
        .arg(VAULT_FLAG)
        .arg(&vault)
        .args(["--input", PROMPT, "--input", FEATURE])
        .output()
        .expect("run aidp run exec");
    assert!(output.status.success(), "{}", describe(&output));
}
