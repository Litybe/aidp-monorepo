use super::*;
use serde_json::json;

#[test]
fn a_response_carries_its_result_or_its_error_only() {
    let done = serde_json::to_string(&<JsonRpcResponse>::result(json!(1), json!({}))).unwrap();
    assert_eq!(done, r#"{"jsonrpc":"2.0","id":1,"result":{}}"#);
    let refused = <JsonRpcResponse>::error(json!("a"), -32601, "unknown");
    assert_eq!(
        serde_json::to_string(&refused).unwrap(),
        r#"{"jsonrpc":"2.0","id":"a","error":{"code":-32601,"message":"unknown"}}"#
    );
}
