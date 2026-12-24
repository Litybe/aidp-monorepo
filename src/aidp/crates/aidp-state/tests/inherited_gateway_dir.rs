//! An `AIDP_GATEWAY_DIR` inherited from the developer's environment is refused by a test binary,
//! unless the test acknowledged it.

use aidp_state::models::constants::paths::{GATEWAY_DIR_ACK_ENV, GATEWAY_DIR_ENV};

const SENTINEL: &str = "sentinel-state-dir";

#[test]
fn an_inherited_state_directory_is_refused_until_acknowledged() {
    std::env::set_var(GATEWAY_DIR_ENV, SENTINEL);
    std::env::remove_var(GATEWAY_DIR_ACK_ENV);
    let error = aidp_state::state_dir().expect_err("the inherited variable must be refused");
    assert!(error.to_string().contains(GATEWAY_DIR_ENV), "{error}");

    std::env::set_var(GATEWAY_DIR_ACK_ENV, SENTINEL);
    assert_eq!(
        aidp_state::state_dir().unwrap(),
        std::path::Path::new(SENTINEL)
    );
    std::env::remove_var(GATEWAY_DIR_ENV);
    std::env::remove_var(GATEWAY_DIR_ACK_ENV);
}
