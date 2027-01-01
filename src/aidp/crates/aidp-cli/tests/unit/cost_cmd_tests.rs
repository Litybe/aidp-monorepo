use super::*;
use crate::models::payload::Payload;

fn point(run_id: &str, total_usd: f64) -> AnomalyPoint {
    AnomalyPoint {
        run_id: run_id.to_string(),
        total_usd,
    }
}

#[test]
fn an_outlier_run_exits_with_a_negative_verdict() {
    let points = vec![
        point("a", 1.00),
        point("b", 1.10),
        point("c", 1.20),
        point("d", 1.30),
        point("e", 20.00),
    ];
    let output = anomaly_report(None, &points);
    assert_eq!(output.exit, Some(ExitStatus::NegativeVerdict));
    let Payload::Json { value, .. } = output.payload else {
        panic!("anomaly report is JSON");
    };
    assert_eq!(value["any_flagged"], serde_json::json!(true));
    assert_eq!(value["points"][4]["flagged"], serde_json::json!(true));
    assert_eq!(value["points"][0]["flagged"], serde_json::json!(false));
}

#[test]
fn identical_costs_flag_nothing_because_the_mad_is_zero() {
    let points = vec![point("a", 2.0), point("b", 2.0), point("c", 2.0)];
    let output = anomaly_report(None, &points);
    assert_eq!(output.exit, None);
}

#[test]
fn cost_points_read_the_costs_stored_for_a_repo_oldest_first() {
    let dir = aidp_testkit::temp_workspace::bound_tempdir();
    let mut costs = Vec::new();
    for (run_id, total) in [
        ("20260102-000000-aaaa", Some(2.0)),
        ("20260101-000000-bbbb", Some(1.0)),
        ("20260103-000000-cccc", None),
    ] {
        let state = aidp_core::models::run_state::RunState {
            run_id: run_id.into(),
            pipeline_id: "dev".into(),
            workspace_root: dir.path().to_path_buf(),
            run_dir: dir.path().join(run_id),
            started_at: "2026-01-01T00:00:00+00:00".into(),
            repo: Some("repo".into()),
            cost: total.map(|total_usd| aidp_core::models::run_state::RunCost {
                total_usd: Some(total_usd),
                tokens_billable: 0,
                pricing_version: None,
                captured_at: String::new(),
                by_model: Default::default(),
            }),
            ..Default::default()
        };
        aidp_core::run::save(&state).unwrap();
        costs.push(state.run_id);
    }
    let points = cost_points(dir.path(), "repo", &None).unwrap();
    let ids: Vec<&str> = points.iter().map(|point| point.run_id.as_str()).collect();
    assert_eq!(ids, vec!["20260101-000000-bbbb", "20260102-000000-aaaa"]);
    assert!(cost_points(dir.path(), "other", &None).unwrap().is_empty());
}

#[test]
fn count_newlines_counts_every_line_break() {
    assert_eq!(count_newlines(&b"a\nb\n\nc"[..]), 3);
    assert_eq!(count_newlines(&b""[..]), 0);
}

#[test]
fn cost_report_keeps_its_text() {
    let report = CostReport {
        by_model: vec![],
        pricing_version: None,
        run_id: "r".into(),
        stages: vec![CostStageRow {
            cost_usd: None,
            model: None,
            source: "unavailable",
            stage: "code".into(),
            tokens: None,
        }],
        total_source: "unavailable",
        total_usd: None,
    };
    assert_eq!(
        serde_json::to_string(&report).unwrap(),
        r#"{"by_model":[],"pricing_version":null,"run_id":"r","stages":[{"cost_usd":null,"model":null,"source":"unavailable","stage":"code","tokens":null}],"total_source":"unavailable","total_usd":null}"#
    );
}

#[test]
fn counterfactual_report_keeps_its_text() {
    let report = CounterfactualReport {
        pricing_version_used: None,
        results: vec![CounterfactualRow {
            actual: 2.0,
            baseline: "b".into(),
            counterfactual: 3.0,
            interpretation: "i".into(),
            savings: 1.0,
            savings_pct: 50.0,
        }],
        run_id: "r",
        warning: "w",
    };
    assert_eq!(
        serde_json::to_string(&report).unwrap(),
        r#"{"pricing_version_used":null,"results":[{"actual":2.0,"baseline":"b","counterfactual":3.0,"interpretation":"i","savings":1.0,"savings_pct":50.0}],"run_id":"r","warning":"w"}"#
    );
}

#[test]
fn ledger_summary_keeps_its_text() {
    let summary = LedgerSummary {
        ledger_path: "l".into(),
        lines_written: 2,
        write_error: None,
    };
    assert_eq!(
        serde_json::to_string(&summary).unwrap(),
        r#"{"ledger_path":"l","lines_written":2,"write_error":null}"#
    );
}

#[test]
fn cost_points_report_a_database_that_cannot_be_read() {
    let dir = aidp_testkit::temp_workspace::bound_tempdir();
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(dir.path()).unwrap();
    database
        .write(|connection| Ok(connection.execute_batch("DROP TABLE runs")?))
        .unwrap();
    assert!(cost_points(dir.path(), "repo", &None).is_err());
}

/// A writer that refuses every byte after its first complete line.
struct OneLine(Vec<u8>);

impl std::io::Write for OneLine {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.0.contains(&b'\n') {
            return Err(std::io::Error::other("disk full"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_write_that_fails_midway_keeps_the_count_of_written_lines() {
    let mut written = 0;
    let outcome = write_rows(
        &mut OneLine(Vec::new()),
        [1, 2, 3].into_iter(),
        &mut written,
    );
    assert!(outcome.is_err());
    assert_eq!(written, 1);
}
