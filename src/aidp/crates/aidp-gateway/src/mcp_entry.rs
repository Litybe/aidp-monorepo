//! One entry of an `mcpServers` table, read the same way by the settings, the agent tools and the hub.

use crate::models::constants::agent_tools::KEY_ENABLED;
use crate::models::constants::mcp_servers::KEY_DISABLED;
use aidp_agents::models::constants::mcp::SERVER_URL_KEY as KEY_SERVER_URL;
use aidp_agents::models::constants::mcp::TYPE_KEY;
use aidp_agents::models::constants::mcp::URL_KEY;
use aidp_agents::McpTransport;
use serde_json::Value;

/// The `url` of the entry, else its `serverUrl`.
pub(crate) fn url(entry: &Value) -> Option<&Value> {
    [URL_KEY, KEY_SERVER_URL]
        .into_iter()
        .filter_map(|key| entry.get(key))
        .find(|value| value.is_string())
}

/// Any `type` but `stdio` is HTTP; without a `type`, an entry with a URL is.
pub(crate) fn transport(entry: &Value) -> McpTransport {
    let http = match entry.get(TYPE_KEY).and_then(Value::as_str) {
        Some(kind) => kind != "stdio",
        None => url(entry).is_some(),
    };
    if http {
        McpTransport::Http
    } else {
        McpTransport::Stdio
    }
}

/// Whether `"enabled": false` or `"disabled": true` switches the entry off.
pub(crate) fn is_off(entry: &Value) -> bool {
    entry.get(KEY_ENABLED).and_then(Value::as_bool) == Some(false)
        || entry.get(KEY_DISABLED).and_then(Value::as_bool) == Some(true)
}
