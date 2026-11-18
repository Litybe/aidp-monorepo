//! An `AIDP_GATEWAY_DIR` inherited from the developer's environment is refused by a test binary,
//! unless the test acknowledged it: the test re-executes this binary with the variable set.

use aidp_state::models::constants::paths::{GATEWAY_DIR_ACK_ENV, GATEWAY_DIR_ENV};
use std::process::Command;

const CHILD_ENV: &str = "AIDP_STATE_TEST_GATEWAY_CHILD";
const TEST_NAME: &str =
    "inherited_gateway_dir::an_inherited_state_directory_is_refused_until_acknowledged";
const EXACT_FLAG: &str = "--exact";
const SENTINEL: &str = "sentinel-state-dir";

fn child(acknowledged: bool) -> bool {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([TEST_NAME, EXACT_FLAG])
        .env(CHILD_ENV, "1")
        .env(GATEWAY_DIR_ENV, SENTINEL)
        .env_remove(GATEWAY_DIR_ACK_ENV);
    if acknowledged {
        command.env(GATEWAY_DIR_ACK_ENV, SENTINEL);
    }
    command.status().unwrap().success()
}

#[test]
fn an_inherited_state_directory_is_refused_until_acknowledged() {
    if std::env::var_os(CHILD_ENV).is_some() {
        let acknowledged = std::env::var_os(GATEWAY_DIR_ACK_ENV).is_some();
        let resolved = aidp_state::state_dir();
        if acknowledged {
            assert_eq!(resolved.unwrap(), std::path::Path::new(SENTINEL));
        } else {
            let error = resolved.expect_err("the inherited variable must be refused");
            assert!(error.to_string().contains(GATEWAY_DIR_ENV), "{error}");
        }
        return;
    }
    assert!(child(false));
    assert!(child(true));
}
