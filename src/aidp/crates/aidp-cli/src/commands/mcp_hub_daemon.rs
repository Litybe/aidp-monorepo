//! The hub's session on the daemon: `GET` and `POST /api/sessions/:id/mcp`.

use aidp_gateway::mcp_hub_session::McpHubSession;
use aidp_gateway::models::mcp_hub_enable_input::McpHubEnableInput;
use aidp_gateway::models::mcp_hub_grants::McpHubGrants;
use aidp_gateway::models::mcp_hub_view::McpHubView;
use aidp_integrations::github_issues::encode_segment;
use aidp_memory::models::constants::remote::BEARER_PREFIX;

use crate::models::constants::mcp_hub::{
    DAEMON_ERROR_CHARS, DAEMON_TIMEOUT, DAEMON_UNAVAILABLE, HEADER_AUTHORIZATION, SESSIONS_PATH,
    SESSION_MCP_PATH,
};

pub struct DaemonHubSession {
    pub base_url: String,
    pub token: Option<String>,
    pub session: String,
}

impl DaemonHubSession {
    fn url(&self) -> String {
        format!(
            "{}{SESSIONS_PATH}/{}{SESSION_MCP_PATH}",
            self.base_url,
            encode_segment(&self.session)
        )
    }

    fn request(&self, method: &str) -> ureq::Request {
        let url = self.url();
        let request = ureq::AgentBuilder::new()
            .timeout(DAEMON_TIMEOUT)
            .build()
            .request(method, &url);
        match &self.token {
            Some(token) => request.set(HEADER_AUTHORIZATION, &format!("{BEARER_PREFIX}{token}")),
            None => request,
        }
    }
}

fn failure(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(code, response) => format!(
            "{DAEMON_UNAVAILABLE}: {code} {}",
            aidp_util::text::head(
                &response.into_string().unwrap_or_default(),
                DAEMON_ERROR_CHARS
            )
        ),
        transport => format!("{DAEMON_UNAVAILABLE}: {transport}"),
    }
}

impl McpHubSession for DaemonHubSession {
    fn grants(&self) -> Result<McpHubGrants, String> {
        let response = self.request("GET").call().map_err(failure)?;
        let view: McpHubView = serde_json::from_reader(response.into_reader())
            .map_err(|error| format!("{DAEMON_UNAVAILABLE}: {error}"))?;
        Ok(McpHubGrants {
            active: view
                .servers
                .into_iter()
                .filter(|server| server.active)
                .map(|server| server.name)
                .collect(),
            denied_tools: view.denied_tools,
        })
    }

    fn enable(&self, server: &str) -> Result<(), String> {
        let body = serde_json::to_string(&McpHubEnableInput {
            server: server.to_string(),
        })
        .map_err(|error| error.to_string())?;
        self.request("POST")
            .set("Content-Type", "application/json")
            .send_string(&body)
            .map(|_| ())
            .map_err(failure)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/mcp_hub_daemon_tests.rs"]
mod tests;
