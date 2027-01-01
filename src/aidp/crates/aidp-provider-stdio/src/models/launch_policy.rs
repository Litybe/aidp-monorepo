/// What one CLI cannot honour at launch, and the text it says it with.
pub struct LaunchPolicy {
    pub unsupported_mcp: &'static str,
    pub unsupported_deny_rules: &'static str,
    pub refusal_head: &'static str,
    pub refusal_tail: &'static str,
    pub budget_rule: &'static str,
    pub allowed_tools_rule: &'static str,
    pub autonomous_rule: &'static str,
    pub mcp_dropped_notice: &'static str,
    /// Set by a CLI that has no permission mode `auto`: such a launch is refusable.
    pub auto_mode_rule: Option<&'static str>,
    /// Set by a CLI that refuses an autonomous launch; the others only report the autonomous rule.
    pub refused_push_branch_prefix: Option<&'static str>,
    /// Set by a CLI that can only ask the model not to use a denied MCP tool; the others refuse it.
    pub denied_mcp_note: Option<&'static str>,
}
