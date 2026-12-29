//! The `aidp mcp` subcommand tree.

use clap::Subcommand;

#[derive(Subcommand)]
pub enum McpOp {
    /// Serve the `rag_search` tool over MCP on stdio (JSON-RPC lines on stdin and stdout).
    Rag {
        /// Project searched when the tool call names none: registered id, name or path.
        #[arg(long, value_name = "KEY_OR_PATH")]
        project: Option<String>,
        /// Daemon base URL; `AIDP_GATEWAY_URL`, then the local default, when omitted.
        #[arg(long, value_name = "URL")]
        daemon_url: Option<String>,
    },
    /// Serve every MCP server of the Hermes and Claude configs behind three tools, over MCP on stdio.
    Hub {
        /// Servers active from the start, besides `aidp-rag`; ignored with `--session`.
        #[arg(long, value_name = "NAMES", value_delimiter = ',')]
        enable: Vec<String>,
        /// Daemon session whose switches and interdictions are read at every call.
        #[arg(long, value_name = "ID")]
        session: Option<String>,
        /// Daemon base URL; `AIDP_GATEWAY_URL`, then the local default, when omitted.
        #[arg(long, value_name = "URL")]
        daemon_url: Option<String>,
        /// Project whose approved `.mcp.json` servers are offered; the current folder when omitted.
        #[arg(long, value_name = "PATH")]
        cwd: Option<std::path::PathBuf>,
    },
    /// Serve the AIDP control tools (health, update, sessions, runs, tickets, flows) over MCP on stdio.
    Control {
        /// Daemon base URL; `AIDP_GATEWAY_URL`, then the local default, when omitted.
        #[arg(long, value_name = "URL")]
        daemon_url: Option<String>,
    },
}
