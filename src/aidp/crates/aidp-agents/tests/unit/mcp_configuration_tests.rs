use super::*;

fn configuration(servers: serde_json::Value) -> McpConfiguration {
    serde_json::from_value(serde_json::json!({
        "servers": servers,
        "environment": { "TOKEN": "private-value" }
    }))
    .unwrap()
}

#[test]
fn a_refusal_names_the_server_the_field_and_the_variable_but_no_value() {
    let refusal = |servers| configuration(servers).validate().unwrap_err().to_string();
    let prefix = "invalid providers config: invalid MCP configuration: ";
    assert_eq!(
        refusal(serde_json::json!([{ "name": "a", "transport": "http" }])),
        format!("{prefix}server `a` needs `url`")
    );
    assert_eq!(
        refusal(serde_json::json!([{
            "name": "a",
            "transport": "http",
            "url": "https://example.test",
            "headers": { "Authorization": "${TOKEN} ${ABSENT}" }
        }])),
        format!("{prefix}server `a`, `headers.Authorization`: no value for variable(s) ABSENT")
    );
}
