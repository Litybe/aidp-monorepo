use crate::models::flow_execution_policy::FlowExecutionPolicy;

const POLICY: &str = r#"{"autonomous":false,"autoApproveGates":[],"strictMcpConfig":true,"mcpConfigId":"ada","mcpServers":[],"deniedShellCommands":["curl"],"deniedMcpTools":{"jira":["create"]},"headless":true}"#;

#[test]
fn the_limits_stay_flat_in_the_body_that_carries_them() {
    let policy: FlowExecutionPolicy = serde_json::from_str(POLICY).unwrap();

    assert_eq!(policy.limits.denied_shell_commands, ["curl"]);
    assert_eq!(serde_json::to_string(&policy).unwrap(), POLICY);
}
