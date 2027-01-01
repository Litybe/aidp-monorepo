use super::*;

#[test]
fn a_tool_list_keeps_the_order_and_nulls_an_invalid_schema() {
    let tools = [
        ToolSpec {
            name: "b",
            description: "second",
            schema: r#"{"type":"object"}"#,
        },
        ToolSpec {
            name: "a",
            description: "first",
            schema: "not json",
        },
    ];

    assert_eq!(
        tools_list_result(&tools),
        json!({ "tools": [
            { "name": "b", "description": "second", "inputSchema": { "type": "object" } },
            { "name": "a", "description": "first", "inputSchema": null },
        ] })
    );
    assert_eq!(tools_list_result(&[]), json!({ "tools": [] }));
}
