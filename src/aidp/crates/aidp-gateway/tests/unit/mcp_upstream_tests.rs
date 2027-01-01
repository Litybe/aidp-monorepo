use super::*;
use aidp_agents::models::constants::json_rpc::METHOD_TOOLS_CALL;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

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

const SPLIT_STREAM: &str = concat!(
    r#"data: {"jsonrpc":"2.0","id":4,"result":12"#,
    "\n",
    "data: 34}\n\n",
);

#[test]
fn data_lines_of_one_event_are_never_glued_together() {
    assert_eq!(
        event_stream_answer(SPLIT_STREAM.as_bytes(), 4),
        Err(McpUpstreamError::Transport(CLOSED.to_string()))
    );
}

struct UnkillableTree {
    polls: Arc<AtomicUsize>,
}

impl SpawnedChild for UnkillableTree {
    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        None
    }
    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        None
    }
    fn id(&self) -> Option<u32> {
        None
    }
    fn wait(&mut self) -> std::io::Result<i32> {
        unreachable!("an unbounded wait")
    }
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        Ok((self.polls.fetch_add(1, Ordering::SeqCst) > 0).then_some(0))
    }
    fn kill(&mut self) -> std::io::Result<()> {
        Ok(())
    }
    fn kill_tree(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("tree"))
    }
}

#[test]
fn a_server_is_reaped_even_when_its_tree_cannot_be_killed() {
    let polls = Arc::new(AtomicUsize::new(0));
    let mut upstream = StdioUpstream::over(Box::new(std::io::sink()), Box::new(std::io::empty()));
    upstream.child = Some(Box::new(UnkillableTree {
        polls: Arc::clone(&polls),
    }));

    drop(upstream);

    assert_eq!(polls.load(Ordering::SeqCst), 2);
}
