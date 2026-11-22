use super::*;
use aidp_core::models::constants::settings_network::DEFAULT_CONNECT_TIMEOUT_SECONDS;
use std::time::Duration;

#[test]
fn it_builds_agents_from_the_network_settings() {
    let network = NetworkSettings {
        connect_timeout_seconds: 3,
        ..NetworkSettings::default()
    };
    assert_eq!(network.connect_timeout(), Duration::from_secs(3));
    assert_ne!(DEFAULT_CONNECT_TIMEOUT_SECONDS, 3);
    let _ = build_agent(&network, false);
    let _ = build_agent(&network, true);
}
