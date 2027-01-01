use super::*;
use crate::models::pipeline::{PlanTasksSpec, ScopeSpec, Stage};
use crate::tokens::TokenUsage;

fn base_stage(name: &str) -> Stage {
    Stage {
        name: name.to_string(),
        description: String::new(),
        policy: vec![],
        r#type: None,
        uses: None,
        composite_entry: None,
        composite_when: vec![],
        agent: None,
        model: None,
        effort: None,
        provider: None,
        skills: vec![],
        skills_by: None,
        needs: vec![],
        inputs: Default::default(),
        outputs: vec![],
        with: Default::default(),
        when: None,
        gate: None,
        scope: None,
        isolation: None,
        tools: None,
        fan_out: None,
        merge_findings: None,
        on_harness_gap: None,
        plan_tasks: None,
        max_iterations: None,
        on_exhausted: None,
        knowledge: None,
        body: vec![],
    }
}

#[test]
fn four_components_and_unknown_tier() {
    let table = PriceTable::embedded();
    assert_eq!(table.tier_key("claude-sonnet-5"), "sonnet");
    assert_eq!(table.tier_key("claude-sonnet-5-6"), "sonnet-5-6");
    assert_eq!(table.tier_key("claude-opus-4-8"), "opus");
    assert_eq!(table.tier_key("claude-opus-5"), "opus");
    assert_eq!(table.tier_key("claude-opus-5-5"), "opus-5-5");
    assert_eq!(table.tier_key("claude-opus-5-6"), "opus-5-6");
    assert_eq!(table.tier_key("claude-fable-5-1"), "fable");
    assert_eq!(table.price("fable").output, 50.0);
    assert_eq!(table.price("opus-5-5").input, 4.0);
    let opus56 = table.price("opus-5-6");
    assert_eq!(opus56.input, 4.0);
    assert_eq!(opus56.output, 20.0);
    assert_eq!(opus56.cache_write_5m, 5.0);
    assert_eq!(opus56.cache_write_1h, 8.0);
    assert_eq!(opus56.cache_read, 0.2);
    let sonnet56 = table.price("sonnet-5-6");
    assert_eq!(sonnet56.input, 2.0);
    assert_eq!(sonnet56.output, 10.0);
    assert_eq!(sonnet56.cache_write_5m, 2.5);
    assert_eq!(sonnet56.cache_write_1h, 4.0);
    assert_eq!(sonnet56.cache_read, 0.1);
    assert_eq!(table.tier_key("gpt-4"), UNKNOWN_TIER);

    let unknown_price = table.price("unknown");
    assert_eq!(unknown_price.input, 0.0);
    assert_eq!(unknown_price.output, 0.0);
    assert_eq!(unknown_price.cache_read, 0.0);

    let unknown_usage = TokenUsage {
        input_tokens: 1000,
        output_tokens: 1000,
        cache_creation_input_tokens: 1000,
        cache_read_input_tokens: 1000,
        total_tokens: 2000,
        billable_total: 4000,
        cache_creation_5m_tokens: 0,
        cache_creation_1h_tokens: 0,
    };
    assert_eq!(table.cost_usd("unknown", &unknown_usage, None), 0.0);

    // Recompute fx01's volumes by hand against the sonnet tier.
    let fx01 = TokenUsage {
        input_tokens: 3,
        output_tokens: 728,
        cache_creation_input_tokens: 60_317,
        cache_read_input_tokens: 19_236,
        total_tokens: 731,
        billable_total: 80_284,
        cache_creation_5m_tokens: 0,
        cache_creation_1h_tokens: 0,
    };
    let p = table.price("sonnet");
    let expected =
        (3.0 * p.input + 728.0 * p.output + 60_317.0 * p.cache_write_5m + 19_236.0 * p.cache_read)
            / 1_000_000.0;
    let got = table.cost_usd("sonnet", &fx01, None);
    assert!(
        (got - expected).abs() < 1e-9,
        "got={got} expected={expected}"
    );

    // Batch service tier halves the cost.
    let batch = table.cost_usd("sonnet", &fx01, Some("batch"));
    assert!((batch - expected * 0.5).abs() < 1e-9);
}

#[test]
fn bucket_is_deterministic() {
    let mut large_stage = base_stage("implement");
    large_stage.plan_tasks = Some(PlanTasksSpec {
        from: "{{ stages.plan.outputs.plan }}".to_string(),
        max: 3,
        kinds: vec![],
        merge_hint: None,
        skills_by_kind: Default::default(),
    });
    assert_eq!(bucket(&large_stage, 100, 0), ComplexityBucket::Large);
    assert_eq!(bucket(&large_stage, 100, 0), ComplexityBucket::Large);

    let mut repo_wide_stage = base_stage("implement2");
    repo_wide_stage.scope = Some(ScopeSpec {
        mode: Some("repo_wide".to_string()),
        allowed: vec![],
        denied: vec![],
        writes: vec![],
        reads: vec![],
    });
    assert_eq!(bucket(&repo_wide_stage, 100, 0), ComplexityBucket::Large);

    let many_files_stage = base_stage("implement3");
    assert_eq!(bucket(&many_files_stage, 100, 6), ComplexityBucket::Large);

    let mut small_stage = base_stage("tiny");
    small_stage.scope = Some(ScopeSpec {
        mode: Some("custom".to_string()),
        allowed: vec!["src/one.rs".to_string()],
        denied: vec![],
        writes: vec!["src/one.rs".to_string()],
        reads: vec![],
    });
    let r1 = bucket(&small_stage, 500, 0);
    let r2 = bucket(&small_stage, 500, 0);
    assert_eq!(r1, ComplexityBucket::Small);
    assert_eq!(r1, r2, "bucket must be idempotent across repeated calls");

    let default_stage = base_stage("plain");
    assert_eq!(bucket(&default_stage, 100, 0), ComplexityBucket::Medium);
}
