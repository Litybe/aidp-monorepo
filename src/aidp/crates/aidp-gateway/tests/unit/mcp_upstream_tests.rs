use super::*;

const SERVER_LINES: &str = concat!(
    r#"{"jsonrpc":"2.0","method":"notifications/message","params":{}}"#,
    "\n",
    r#"{"jsonrpc":"2.0","id":1,"method":"roots/list"}"#,
    "\n",
    r#"{"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"image","data":"AA=="}]}}"#,
    "\n",
);
const EVENT_STREAM: &str = concat!(
    "event: message\n",
    r#"data: {"jsonrpc":"2.0","method":"notifications/progress"}"#,
    "\n\n",
    r#"data: {"jsonrpc":"2.0","id":4,"error":{"code":-32000,"message":"refused"}}"#,
    "\n\n",
);

#[test]
fn stdio_skips_notifications_and_server_requests_until_the_reply() {
    let mut upstream = StdioUpstream::over(
        Box::new(std::io::sink()),
        Box::new(std::io::Cursor::new(SERVER_LINES)),
    );
    let reply = upstream
        .request(METHOD_TOOLS_CALL, Value::Null, HANDSHAKE_TIMEOUT)
        .expect("reply");
    assert_eq!(reply["content"][0]["type"], "image");
    assert_eq!(
        upstream.request(METHOD_TOOLS_CALL, Value::Null, HANDSHAKE_TIMEOUT),
        Err(McpUpstreamError::Transport(CLOSED.to_string()))
    );
}

#[test]
fn an_event_stream_is_read_up_to_the_matching_id() {
    assert_eq!(
        event_stream_answer(EVENT_STREAM.as_bytes(), 4),
        Err(McpUpstreamError::Rpc("refused".to_string()))
    );
    assert_eq!(
        event_stream_answer(EVENT_STREAM.as_bytes(), 9),
        Err(McpUpstreamError::Transport(CLOSED.to_string()))
    );
}
