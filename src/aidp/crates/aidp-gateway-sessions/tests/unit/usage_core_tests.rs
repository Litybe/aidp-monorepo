use super::*;
use aidp_gateway_base::models::{origin::Origin, token_totals::TokenTotals};
use aidp_testkit::temp_workspace::TempWorkspace;

fn temp_dir(tag: &str) -> TempWorkspace {
    TempWorkspace::new(&format!("usage-test-{tag}"))
}

struct MkSession<'a> {
    id: &'a str,
    project_id: &'a str,
    project_name: &'a str,
    template_id: Option<&'a str>,
    origin_kind: &'a str,
    started_at: &'a str,
    turns: u32,
    cost_usd: Option<f64>,
    usage: Option<TokenTotals>,
}

impl<'a> Default for MkSession<'a> {
    fn default() -> Self {
        Self {
            id: "",
            project_id: "p1",
            project_name: "Project One",
            template_id: None,
            origin_kind: "cli",
            started_at: "",
            turns: 0,
            cost_usd: None,
            usage: None,
        }
    }
}

fn mk_session(args: MkSession) -> SessionRecord {
    SessionRecord {
        mcp_config_id: None,
        provider: None,
        provider_session_id: None,
        id: args.id.to_string(),
        project_id: args.project_id.to_string(),
        project_name: args.project_name.to_string(),
        cwd: "/repo".to_string(),
        engine: "v7".to_string(),
        template_id: args.template_id.map(|s| s.to_string()),
        target: None,
        inputs: None,
        prompt: "do stuff".to_string(),
        permission_mode: "default".to_string(),
        effective_permission_mode: None,
        model: None,
        effort: None,
        max_budget_usd: None,
        status: aidp_gateway_base::models::enums::session_status::SessionStatus::Done,
        started_at: args.started_at.to_string(),
        ended_at: None,
        last_activity_at: None,
        start_sha: None,
        exit_code: None,
        claude_session_id: None,
        resumed_from: None,
        resumed: false,
        cost_usd: args.cost_usd,
        cost_base_usd: None,
        turns: args.turns,
        last_text: None,
        pending_question: None,
        origin: Origin::new(args.origin_kind),
        automation_id: None,
        automation_run_id: None,
        workflow_run_id: None,
        event_count: 0,
        auto_close: false,
        usage: args.usage,
        title: None,
        pinned: false,
        archived: false,
        unread: false,
        color: None,
        icon: None,
        context_from: None,
        chain_depth: None,
        workspace: None,
        warnings: Vec::new(),
        headless: false,
        context: None,
        tasks: Vec::new(),
    }
}

fn mk_usage(input: u64, output: u64, cache_read: u64, cache_create: u64) -> TokenTotals {
    TokenTotals {
        input,
        output,
        cache_read,
        cache_create,
    }
}

#[test]
fn normalize_bound_expands_a_bare_date() {
    assert_eq!(normalize_bound("2026-09-10"), "2026-09-10T00:00:00.000Z");
    assert_eq!(
        normalize_bound("2026-09-10T12:00:00.000Z"),
        "2026-09-10T12:00:00.000Z"
    );
    assert_eq!(
        normalize_bound("  2026-09-10  "),
        "2026-09-10T00:00:00.000Z"
    );
}

#[test]
fn in_range_is_from_inclusive_and_to_exclusive() {
    assert!(in_range(
        "2026-09-10T00:00:00.000Z",
        Some("2026-09-10T00:00:00.000Z"),
        Some("2026-09-11T00:00:00.000Z")
    ));
    assert!(!in_range(
        "2026-09-11T00:00:00.000Z",
        Some("2026-09-10T00:00:00.000Z"),
        Some("2026-09-11T00:00:00.000Z")
    ));
    assert!(!in_range(
        "2026-09-09T23:59:59.000Z",
        Some("2026-09-10T00:00:00.000Z"),
        None
    ));
    assert!(in_range("2026-09-10T00:00:00.000Z", None, None));
}

#[test]
fn aggregate_by_day_sums_tokens_cost_sessions_and_turns() {
    let records = vec![
        mk_session(MkSession {
            id: "s1",
            template_id: Some("dev"),
            started_at: "2026-09-10T08:00:00.000Z",
            turns: 3,
            cost_usd: Some(1.5),
            usage: Some(mk_usage(100, 50, 10, 5)),
            ..Default::default()
        }),
        mk_session(MkSession {
            id: "s2",
            template_id: Some("dev"),
            started_at: "2026-09-10T09:00:00.000Z",
            turns: 2,
            cost_usd: Some(0.5),
            usage: Some(mk_usage(20, 10, 0, 0)),
            ..Default::default()
        }),
        mk_session(MkSession {
            id: "s3",
            template_id: Some("dev"),
            started_at: "2026-09-11T09:00:00.000Z",
            turns: 1,
            cost_usd: Some(2.0),
            usage: Some(mk_usage(5, 5, 0, 0)),
            ..Default::default()
        }),
    ];
    let report = aggregate(&records, None, None, "day").unwrap();
    assert_eq!(report.buckets.len(), 2);
    let day1 = &report.buckets[0];
    assert_eq!(day1.key, "2026-09-10");
    assert_eq!(day1.input_tokens, 120);
    assert_eq!(day1.output_tokens, 60);
    assert_eq!(day1.cache_read_tokens, 10);
    assert_eq!(day1.cache_create_tokens, 5);
    assert_eq!(day1.total_tokens, 195);
    assert!((day1.estimated_cost_usd - 2.0).abs() < 1e-9);
    assert_eq!(day1.sessions, 2);
    assert_eq!(day1.turns, 5);

    let day2 = &report.buckets[1];
    assert_eq!(day2.key, "2026-09-11");
    assert_eq!(day2.sessions, 1);

    assert_eq!(report.totals.key, "total");
    assert_eq!(report.totals.sessions, 3);
    assert_eq!(report.totals.turns, 6);
    assert!((report.totals.estimated_cost_usd - 4.0).abs() < 1e-9);
}

#[test]
fn aggregate_by_project_carries_the_project_name_as_label() {
    let records = vec![mk_session(MkSession {
        id: "s1",
        template_id: Some("dev"),
        started_at: "2026-09-10T08:00:00.000Z",
        turns: 1,
        ..Default::default()
    })];
    let report = aggregate(&records, None, None, "project").unwrap();
    assert_eq!(report.buckets.len(), 1);
    assert_eq!(report.buckets[0].key, "p1");
    assert_eq!(report.buckets[0].label.as_deref(), Some("Project One"));
}

#[test]
fn aggregate_by_template_groups_a_missing_template_under_none() {
    let records = vec![
        mk_session(MkSession {
            id: "s1",
            started_at: "2026-09-10T08:00:00.000Z",
            turns: 1,
            ..Default::default()
        }),
        mk_session(MkSession {
            id: "s2",
            template_id: Some("dev"),
            started_at: "2026-09-10T08:00:00.000Z",
            turns: 1,
            ..Default::default()
        }),
    ];
    let report = aggregate(&records, None, None, "template").unwrap();
    let keys: Vec<&str> = report.buckets.iter().map(|b| b.key.as_str()).collect();
    assert!(keys.contains(&"none"));
    assert!(keys.contains(&"dev"));
}

#[test]
fn aggregate_by_origin_groups_on_origin_kind() {
    let records = vec![
        mk_session(MkSession {
            id: "s1",
            started_at: "2026-09-10T08:00:00.000Z",
            turns: 1,
            ..Default::default()
        }),
        mk_session(MkSession {
            id: "s2",
            origin_kind: "automation",
            started_at: "2026-09-10T08:00:00.000Z",
            turns: 1,
            ..Default::default()
        }),
    ];
    let report = aggregate(&records, None, None, "origin").unwrap();
    let keys: Vec<&str> = report.buckets.iter().map(|b| b.key.as_str()).collect();
    assert!(keys.contains(&"cli"));
    assert!(keys.contains(&"automation"));
}

#[test]
fn aggregate_rejects_an_unknown_group_by() {
    let err = aggregate(&[], None, None, "week").unwrap_err().to_string();
    assert_eq!(
        err,
        "groupBy must be one of day|project|template|origin|ticket|model|stage|route"
    );
}

#[test]
fn aggregate_counts_a_record_without_usage_as_one_session_with_zero_tokens() {
    let records = vec![mk_session(MkSession {
        id: "s1",
        started_at: "2026-09-10T08:00:00.000Z",
        turns: 4,
        ..Default::default()
    })];
    let report = aggregate(&records, None, None, "day").unwrap();
    assert_eq!(report.totals.sessions, 1);
    assert_eq!(report.totals.turns, 4);
    assert_eq!(report.totals.total_tokens, 0);
    assert_eq!(report.totals.estimated_cost_usd, 0.0);
}

fn mk_rate_limit(
    status: &str,
    five_hour_resets_at: Option<i64>,
    observed_at: i64,
) -> RateLimitInfo {
    RateLimitInfo {
        status: status.to_string(),
        is_using_overage: false,
        five_hour: five_hour_resets_at.map(|resets_at| {
            aidp_agents::models::rate_limit_window::RateLimitWindow {
                utilization: 0.5,
                resets_at,
            }
        }),
        seven_day: None,
        observed_at,
    }
}

#[test]
fn rate_limit_history_round_trips_newest_first() {
    let _ws = temp_dir("history");
    let dir = _ws.path();
    append_rate_limit(dir, &mk_rate_limit("ok", Some(1000), 1));
    append_rate_limit(dir, &mk_rate_limit("ok", Some(2000), 2));
    append_rate_limit(dir, &mk_rate_limit("ok", Some(3000), 3));

    let history = read_rate_limit_history(dir, 0);
    assert_eq!(history.len(), 3);
    assert_eq!(history[0].observed_at, 3);
    assert_eq!(history[1].observed_at, 2);
    assert_eq!(history[2].observed_at, 1);

    let limited = read_rate_limit_history(dir, 2);
    assert_eq!(limited.len(), 2);
    assert_eq!(limited[0].observed_at, 3);
    assert_eq!(limited[1].observed_at, 2);
}

#[test]
fn latest_live_snapshot_ignores_a_window_that_already_reset() {
    let _ws = temp_dir("live");
    let dir = _ws.path();
    // resets_at is in seconds; now_ms in milliseconds.
    append_rate_limit(dir, &mk_rate_limit("ok", Some(1_000), 1)); // resets at 1_000_000 ms
    let now_ms = 2_000_000; // after the reset
    assert!(latest_live_snapshot(dir, now_ms).is_none());

    let _ws2 = temp_dir("live2");
    let dir2 = _ws2.path();
    append_rate_limit(dir2, &mk_rate_limit("ok", Some(3_000), 1)); // resets at 3_000_000 ms
    let now_ms2 = 2_000_000; // before the reset
    let live = latest_live_snapshot(dir2, now_ms2);
    assert!(live.is_some());
    assert_eq!(live.unwrap().observed_at, 1);

    let _ws3 = temp_dir("live3");
    let dir3 = _ws3.path();
    assert!(latest_live_snapshot(dir3, 0).is_none());
}
