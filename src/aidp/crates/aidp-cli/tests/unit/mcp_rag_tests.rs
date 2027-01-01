use super::*;
use crate::commands::mcp::stdio::LineHandler;
use aidp_memory::models::code_node::CodeNode;
use std::sync::Mutex;

const INITIALIZE: &str =
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#;
const TOOLS_LIST: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;
const TOOLS_CALL: &str = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"rag_search","arguments":{"query":"unity lock","sources":["bible"],"k":3}}}"#;
const INITIALIZED_NOTIFICATION: &str = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;

const GRAPH_CALL: &str = r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"code_graph","arguments":{"action":"callers","symbol":"Jump"}}}"#;

const SEVERAL_PROJECTS: &str = "several projects registered";

type FakeHits = Vec<(&'static str, &'static str)>;

struct FakeBackend {
    reply: Result<(FakeHits, bool), &'static str>,
    seen: Mutex<Vec<(String, Option<String>, usize)>>,
}

impl RagBackend for FakeBackend {
    fn search(&self, arguments: &RagSearchArguments) -> Result<RagSearchReply, String> {
        self.seen.lock().unwrap().push((
            arguments.query.clone(),
            arguments.project.clone(),
            arguments.k,
        ));
        let (hits, fallback) = self.reply.clone().map_err(str::to_string)?;
        Ok(RagSearchReply {
            hits: hits
                .into_iter()
                .map(|(via, text)| HitView {
                    id: "id".to_string(),
                    source: "bible".to_string(),
                    path: "BIBLE/lock.md".to_string(),
                    lines: "L3-L9".to_string(),
                    citation: "BIBLE/lock.md:L3-L9".to_string(),
                    title: "Editor lock".to_string(),
                    score: 0.5,
                    via: via.to_string(),
                    text: text.to_string(),
                })
                .collect(),
            fallback,
        })
    }

    fn graph(&self, query: &GraphQuery) -> Result<GraphResult, String> {
        self.seen.lock().unwrap().push((
            query.symbol.clone(),
            Some(query.project.clone()),
            query.limit,
        ));
        self.reply.clone().map_err(str::to_string)?;
        Ok(GraphResult {
            action: query.action,
            symbol: query.symbol.clone(),
            nodes: vec![CodeNode {
                id: "jump".to_string(),
                name: "Jump".to_string(),
                kind: "method".to_string(),
                file_path: "Player.cs".to_string(),
                start_line: 9,
                end_line: 13,
                signature: "public void Jump()".to_string(),
            }],
            edges: Vec::new(),
            paths: Vec::new(),
            truncated: false,
        })
    }
}

fn fake(hits: Vec<(&'static str, &'static str)>, fallback: bool) -> FakeBackend {
    FakeBackend {
        reply: Ok((hits, fallback)),
        seen: Mutex::new(Vec::new()),
    }
}

fn answer(backend: &FakeBackend, line: &str) -> Value {
    let server = McpRagServer {
        backend,
        project: Some("run-project".to_string()),
    };
    serde_json::from_str(&server.handle_line(line).unwrap()).unwrap()
}

#[test]
fn initialize_announces_the_tools_capability() {
    let reply = answer(&fake(vec![], false), INITIALIZE);
    assert_eq!(reply["id"], 1);
    assert_eq!(reply["result"]["protocolVersion"], "2024-11-05");
    assert!(reply["result"]["capabilities"]["tools"].is_object());
    assert_eq!(reply["result"]["serverInfo"]["name"], "aidp-rag");
}

#[test]
fn tools_list_returns_the_rag_search_schema() {
    let reply = answer(&fake(vec![], false), TOOLS_LIST);
    let tool = &reply["result"]["tools"][0];
    assert_eq!(tool["name"], "rag_search");
    assert_eq!(tool["inputSchema"]["required"][0], "query");
    assert!(
        tool["inputSchema"]["properties"]["sources"]["items"]["enum"]
            .as_array()
            .unwrap()
            .contains(&Value::from("memory"))
    );
}

#[test]
fn tools_list_also_exposes_code_graph() {
    let reply = answer(&fake(vec![], false), TOOLS_LIST);
    assert_eq!(reply["result"]["tools"].as_array().unwrap().len(), 2);
    let tool = &reply["result"]["tools"][1];
    assert_eq!(tool["name"], GRAPH_TOOL_NAME);
    assert_eq!(
        tool["inputSchema"]["required"],
        serde_json::json!(["action", "symbol"])
    );
}

#[test]
fn tools_call_code_graph_returns_the_skeleton() {
    let backend = fake(vec![], false);
    let reply = answer(&backend, GRAPH_CALL);
    assert_eq!(reply["result"]["isError"], false);
    assert_eq!(
        reply["result"]["content"][0]["text"],
        "callers Jump\nmethod Jump \u{2014} Player.cs:9-13 | public void Jump()\n"
    );
    assert_eq!(
        backend.seen.lock().unwrap()[0],
        (
            "Jump".to_string(),
            Some("run-project".to_string()),
            DEFAULT_LIMIT
        )
    );
    let bad_action = GRAPH_CALL.replace("callers", "nope");
    assert_eq!(
        answer(&backend, &bad_action)["error"]["code"],
        CODE_INVALID_PARAMS
    );
}

#[test]
fn tools_call_renders_hits_and_defaults_the_project() {
    let backend = fake(vec![("hybrid", "the editor lock text")], false);
    let reply = answer(&backend, TOOLS_CALL);
    let text = reply["result"]["content"][0]["text"].as_str().unwrap();
    assert_eq!(reply["result"]["isError"], false);
    assert!(text.starts_with("rag_search: 1 hit(s) | hybrid"));
    assert!(text.contains("BIBLE/lock.md:L3-L9 | Editor lock | bible | 0.500"));
    assert!(text.contains("the editor lock text"));
    assert_eq!(
        backend.seen.lock().unwrap()[0],
        ("unity lock".to_string(), Some("run-project".to_string()), 3)
    );
}

#[test]
fn tools_call_says_lexical_only_without_a_vector_hit_and_after_a_fallback() {
    let bm25 = answer(&fake(vec![("bm25", "text")], false), TOOLS_CALL);
    assert!(bm25["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .starts_with("rag_search: 1 hit(s) | lexical only"));
    let fallback = answer(&fake(vec![], true), TOOLS_CALL);
    let text = fallback["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("rag_search: no hit | lexical only (daemon did not answer"));
}

#[test]
fn an_error_the_daemon_answers_is_not_hidden_by_the_local_index() {
    let refused = ureq::Response::new(400, "Bad Request", SEVERAL_PROJECTS).unwrap();
    let outcome: Result<Value, String> =
        daemon_or_local(Err(ureq::Error::Status(400, refused)), || Ok(Value::Null));
    assert_eq!(
        outcome.unwrap_err(),
        format!("daemon answered 400: {SEVERAL_PROJECTS}")
    );
}

#[test]
fn a_failing_backend_is_a_tool_error_not_a_protocol_error() {
    let backend = FakeBackend {
        reply: Err("boom"),
        seen: Mutex::new(Vec::new()),
    };
    let reply = answer(&backend, TOOLS_CALL);
    assert_eq!(reply["result"]["isError"], true);
    assert_eq!(reply["result"]["content"][0]["text"], "boom");
}

#[test]
fn malformed_requests_get_json_rpc_errors() {
    let backend = fake(vec![], false);
    assert_eq!(answer(&backend, "{not json")["error"]["code"], -32700);
    assert_eq!(answer(&backend, r#"{"id":1}"#)["error"]["code"], -32600);
    assert_eq!(
        answer(&backend, r#"{"id":4,"method":"nope"}"#)["error"]["code"],
        -32601
    );
    let missing_query =
        r#"{"id":5,"method":"tools/call","params":{"name":"rag_search","arguments":{}}}"#;
    assert_eq!(answer(&backend, missing_query)["error"]["code"], -32602);
    let unknown_tool = r#"{"id":6,"method":"tools/call","params":{"name":"other"}}"#;
    assert_eq!(answer(&backend, unknown_tool)["error"]["code"], -32602);
    let bad_source = r#"{"id":7,"method":"tools/call","params":{"name":"rag_search","arguments":{"query":"q","sources":["nope"]}}}"#;
    assert_eq!(answer(&backend, bad_source)["result"]["isError"], true);
    assert!(backend.seen.lock().unwrap().is_empty());
}

#[test]
fn serve_answers_each_line_and_stays_silent_on_notifications() {
    let backend = fake(vec![], false);
    let server = McpRagServer {
        backend: &backend,
        project: None,
    };
    let input = format!("{INITIALIZE}\n{INITIALIZED_NOTIFICATION}\n\n{{bad\n{TOOLS_LIST}\n");
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output, &server).unwrap();
    let lines: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["id"], 1);
    assert_eq!(lines[1]["error"]["code"], -32700);
    assert_eq!(lines[2]["id"], 2);
}

#[test]
fn serve_answers_an_oversized_line_with_invalid_request_and_goes_on() {
    let backend = fake(vec![], false);
    let server = McpRagServer {
        backend: &backend,
        project: None,
    };
    let input = format!(
        "{}\n{TOOLS_LIST}\n",
        "a".repeat(MAX_LINE_BYTES as usize + 10)
    );
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output, &server).unwrap();
    let lines: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["error"]["code"], CODE_INVALID_REQUEST);
    assert_eq!(lines[1]["id"], 2);
}

#[test]
fn the_installed_state_directory_is_the_one_beside_bin_that_holds_a_database() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("bin").join("aidp.exe");
    assert_eq!(installed_state_dir(&executable), None);
    let gateway = root.path().join(GATEWAY_DIR_NAME);
    std::fs::create_dir_all(&gateway).unwrap();
    std::fs::write(gateway.join(DB_FILE), "").unwrap();
    assert_eq!(installed_state_dir(&executable), Some(gateway));
}

#[test]
fn the_hand_written_schemas_name_the_values_the_code_applies() {
    let search: serde_json::Value = serde_json::from_str(TOOL_INPUT_SCHEMA).unwrap();
    let mut advertised: Vec<&str> = search["properties"]["sources"]["items"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect();
    let mut sources = aidp_memory::models::enums::source::Source::LABELS.to_vec();
    advertised.sort_unstable();
    sources.sort_unstable();
    assert_eq!(advertised, sources);
    assert_eq!(
        search["properties"]["k"]["description"],
        format!(
            "Hits before packing (default {}).",
            crate::models::constants::mcp_rag::DEFAULT_K
        )
    );
    assert_eq!(
        search["properties"]["budget"]["description"],
        format!(
            "Token budget of the excerpts (default {}).",
            aidp_memory::models::constants::limits::DEFAULT_SEARCH_BUDGET
        )
    );

    let graph: serde_json::Value = serde_json::from_str(GRAPH_TOOL_INPUT_SCHEMA).unwrap();
    assert_eq!(
        graph["properties"]["action"]["enum"],
        serde_json::json!(aidp_memory::models::enums::graph_action::GraphAction::LABELS)
    );
    assert_eq!(
        graph["properties"]["depth"]["description"],
        format!(
            "Edges followed (default {}).",
            aidp_memory::models::constants::code_graph::DEFAULT_DEPTH
        )
    );
    assert_eq!(
        graph["properties"]["limit"]["description"],
        format!(
            "Most symbols returned (default {}).",
            aidp_memory::models::constants::code_graph::DEFAULT_LIMIT
        )
    );
}
