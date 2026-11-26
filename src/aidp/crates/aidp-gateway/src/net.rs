//! The gateway's single outbound HTTP agent, with explicit timeouts.

use aidp_core::models::network_settings::NetworkSettings;
use aidp_core::settings::current;
use std::sync::OnceLock;

static LONG_AGENT: OnceLock<ureq::Agent> = OnceLock::new();
static AGENT: OnceLock<ureq::Agent> = OnceLock::new();

/// Builds an agent from the settings; `long` selects the git-work read timeout.
pub fn build_agent(network: &NetworkSettings, long: bool) -> ureq::Agent {
    let read = if long {
        network.long_read_timeout()
    } else {
        network.read_timeout()
    };
    ureq::AgentBuilder::new()
        .timeout_connect(network.connect_timeout())
        .timeout_read(read)
        .timeout_write(network.write_timeout())
        .build()
}

/// The shared agent every outbound gateway call goes through (CLI client, webhooks, notifications).
/// Built on first use from the settings; a change applies after a daemon restart.
pub fn agent() -> &'static ureq::Agent {
    AGENT.get_or_init(|| build_agent(&current().network, false))
}

/// Like [`agent`], with a read timeout fit for slow git operations.
pub fn long_agent() -> &'static ureq::Agent {
    LONG_AGENT.get_or_init(|| build_agent(&current().network, true))
}

#[cfg(test)]
#[path = "../tests/unit/net_tests.rs"]
mod tests;
