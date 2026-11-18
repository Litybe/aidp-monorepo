//! Runs the whole workspace suite with `AIDP_GATEWAY_DIR` and `AIDP_VAULT` pointing at sentinel
//! paths that do not exist, and fails when the suite created or touched either of them or the
//! default state of its home directory. Slow, so ignored by default:
//! `cargo test -p aidp-testkit --test sentinel_state -- --ignored`.

use std::path::Path;
use std::process::Command;

const GATEWAY_DIR_ENV: &str = "AIDP_GATEWAY_DIR";
const VAULT_ENV: &str = "AIDP_VAULT";
const AIDP_PREFIX: &str = "AIDP_";
const WORKSPACE_LEVELS_UP: &str = "../..";
const SENTINEL_STATE: &str = "sentinel-state";
const SENTINEL_VAULT: &str = "sentinel-vault";
const HOME_DIR: &str = "home";
const DEFAULT_STATE_DB: &str = ".aidp/gateway/state.db";
const CARGO_ENV: &str = "CARGO";
const ENV_RUST_BACKTRACE: &str = "RUST_BACKTRACE";

fn entries(path: &Path) -> Vec<String> {
    std::fs::read_dir(path)
        .map(|listing| {
            listing
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
#[ignore = "runs the whole workspace suite"]
fn the_suite_never_touches_an_inherited_state_directory_or_vault() {
    let scratch = tempfile::tempdir().unwrap();
    let sentinel_state = scratch.path().join(SENTINEL_STATE);
    let sentinel_vault = scratch.path().join(SENTINEL_VAULT);
    let home = scratch.path().join(HOME_DIR);
    std::fs::create_dir_all(&home).unwrap();
    let mut suite = Command::new(std::env::var_os(CARGO_ENV).unwrap_or_else(|| "cargo".into()));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with(AIDP_PREFIX) {
            suite.env_remove(name);
        }
    }
    let status = suite
        .args(["test", "--workspace", "--no-fail-fast"])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join(WORKSPACE_LEVELS_UP))
        .env_remove(ENV_RUST_BACKTRACE)
        .env(GATEWAY_DIR_ENV, &sentinel_state)
        .env(VAULT_ENV, &sentinel_vault)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .status()
        .expect("run the workspace suite");
    eprintln!("the suite ended with {status}");
    assert!(
        !sentinel_state.exists(),
        "the suite created {}: {:?}",
        sentinel_state.display(),
        entries(&sentinel_state)
    );
    assert!(
        !sentinel_vault.exists(),
        "the suite created {}: {:?}",
        sentinel_vault.display(),
        entries(&sentinel_vault)
    );
    assert!(
        !home.join(DEFAULT_STATE_DB).exists(),
        "the suite created the default state database"
    );
}
