//! Names, limits and texts of the `aidp mcp rag` server.

pub const PROTOCOL_VERSION: &str = "2024-11-05";
pub const JSON_RPC_VERSION: &str = "2.0";
pub const SERVER_NAME: &str = "aidp-rag";
pub const TOOL_NAME: &str = "rag_search";
pub const METHOD_INITIALIZE: &str = "initialize";
pub const METHOD_PING: &str = "ping";
pub const METHOD_TOOLS_LIST: &str = "tools/list";
pub const METHOD_TOOLS_CALL: &str = "tools/call";
pub const NOTIFICATION_PREFIX: &str = "notifications/";
pub const CODE_PARSE_ERROR: i32 = -32700;
pub const CODE_INVALID_REQUEST: i32 = -32600;
pub const CODE_METHOD_NOT_FOUND: i32 = -32601;
pub const CODE_INVALID_PARAMS: i32 = -32602;
pub const MAX_LINE_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_REPLY_BYTES: u64 = 4 * 1024 * 1024;
pub const LINE_TOO_LONG: &str = "request line too long";
pub const DEFAULT_K: usize = 10;
pub const DEFAULT_BUDGET: usize = 1500;
pub const SEARCH_PATH: &str = "/api/rag/search";
pub const READ_TIMEOUT_SECS: u64 = 20;
pub const CONNECT_TIMEOUT_MS: u64 = 500;
pub const HYBRID_VIAS: [&str; 2] = ["hybrid", "vector"];
pub const MODE_HYBRID: &str = "hybrid";
pub const MODE_LEXICAL: &str = "lexical only";
pub const MODE_LEXICAL_FALLBACK: &str =
    "lexical only (daemon did not answer, searched the local index)";
pub const NO_HIT: &str = "no hit";
pub const LOCAL_INDEX_EMPTY: &str =
    "rag unavailable, this is not an empty result: the daemon did not answer and the local index holds nothing for";
pub const UNKNOWN_TOOL: &str = "unknown tool";
pub const TOOL_DESCRIPTION: &str = "Search the project's RAG index (BIBLE, docs, code, knowledge notes, curated memories, tickets). Call it first for any question on how the project works (pipelines, flows, commands, rules, game design), before opening files. Returns cited excerpts as `path:Lstart-Lend`, ranked, within a token budget.";
pub const TOOL_INPUT_SCHEMA: &str = r#"{"type":"object","properties":{"query":{"type":"string","description":"The question or keywords."},"project":{"type":"string","description":"Registered project name or id, not a path; needed outside a pipeline run (an error lists the names)."},"sources":{"type":"array","items":{"type":"string","enum":["bible","doc","code","knowledge","ticket","memory"]},"description":"Restrict to these sources; all when omitted."},"path":{"type":"string","description":"Restrict to paths matching this glob."},"k":{"type":"integer","description":"Hits before packing (default 10)."},"budget":{"type":"integer","description":"Token budget of the excerpts (default 1500)."}},"required":["query"]}"#;
pub const GRAPH_TOOL_NAME: &str = "code_graph";
pub const GRAPH_PATH: &str = "/api/rag/graph";
pub const GRAPH_TOOL_DESCRIPTION: &str = "Query the project's code graph: callers, callees, impact, path (with `target`) or symbol. Returns a compact skeleton of symbols, `file:lines`, signatures and links, never source code. Use it before reading code to find what depends on what.";
pub const GRAPH_TOOL_INPUT_SCHEMA: &str = r#"{"type":"object","properties":{"action":{"type":"string","enum":["callers","callees","impact","path","symbol"],"description":"The structural question."},"symbol":{"type":"string","description":"Symbol name or id."},"target":{"type":"string","description":"End symbol of a path query."},"project":{"type":"string","description":"Registered project name or id, not a path; needed outside a pipeline run (an error lists the names)."},"depth":{"type":"integer","description":"Edges followed (default 2)."},"limit":{"type":"integer","description":"Most symbols returned (default 40)."}},"required":["action","symbol"]}"#;
