use super::*;

#[test]
fn a_ledger_line_keeps_its_keys_and_their_order() {
    let row = LedgerRow {
        agent_id: "a1",
        agent_type: None,
        bucket: "medium",
        cost_usd: Some(0.5),
        gate: None,
        has_blocking_findings: None,
        loop_iters: Some(2),
        model_pinned: Some("m"),
        model_used: Some("m"),
        pricing_version: Some("p1"),
        repo: "r",
        run_id: "run",
        schema_valid: true,
        stage: Some("plan"),
        status: Some(StageStatus::Success),
        task_id: None,
        template: "dev",
        tokens: TokenBreakdown {
            cache_creation: 3,
            cache_read: 4,
            input: 1,
            output: 2,
        },
        tokens_source: "jsonl",
        v: 1,
    };
    assert_eq!(
        serde_json::to_string(&row).unwrap(),
        r#"{"agent_id":"a1","agent_type":null,"bucket":"medium","cost_usd":0.5,"gate":null,"has_blocking_findings":null,"loop_iters":2,"model_pinned":"m","model_used":"m","pricing_version":"p1","repo":"r","run_id":"run","schema_valid":true,"stage":"plan","status":"success","task_id":null,"template":"dev","tokens":{"cache_creation":3,"cache_read":4,"input":1,"output":2},"tokens_source":"jsonl","v":1}"#
    );
}
