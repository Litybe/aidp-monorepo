use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/findings"
    ))
    .join(name)
}

fn input(label: &str, name: &str) -> MergeInput {
    MergeInput {
        label: label.to_string(),
        path: fixture(name),
    }
}

fn finding_of(id: &str, severity: Severity) -> Finding {
    Finding {
        id: id.to_string(),
        severity,
        category: "correctness".to_string(),
        file: None,
        line: None,
        title: "t".to_string(),
        description: None,
        suggestion: None,
        related_ids: Vec::new(),
        location: None,
        kind: None,
        criterion: None,
        closes_when: None,
    }
}

// F-9: `validate_counts` and `recompute_counts` both delegate to `tally` —
// one finding of each severity, all four counters must land right.
#[test]
fn tally_counts_every_severity_arm() {
    let findings = vec![
        finding_of("F-1", Severity::Blocking),
        finding_of("F-2", Severity::Major),
        finding_of("F-3", Severity::Minor),
        finding_of("F-4", Severity::Info),
    ];
    let counts = tally(&findings);
    assert_eq!(
        counts,
        SeverityCounts {
            blocking: 1,
            major: 1,
            minor: 1,
            info: 1,
        }
    );
}

#[test]
fn it_merge_four_axes_one_blocking_sets_has_blocking_findings() {
    // 4 axes: correctness (1 blocking), security (0, all skip), perf (1
    // blocking — a duplicate collapsed by the dedup test below), and a
    // valid stand-in maintainability axis with self-consistent counts.
    // `maintainability-bad-counts.json` is deliberately invalid and is
    // exercised by its own error test, not this success path.
    let dir = std::env::temp_dir().join(format!("aidp-findings-4ax-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let maint_ok = dir.join("maintainability-ok.json");
    std::fs::write(
        &maint_ok,
        serde_json::json!({
            "schema_version": 1,
            "run_id": "run-c6-fixture",
            "iter": 0,
            "generated_at": "2026-09-09T10:00:00Z",
            "severity_counts": { "blocking": 0, "major": 0, "minor": 1, "info": 0 },
            "has_blocking_findings": false,
            "findings": [
                { "id": "F-1", "severity": "minor", "category": "maintainability", "file": "src/bar.rs", "line": 5, "title": "Unclear name" }
            ],
            "checks": []
        })
        .to_string(),
    )
    .unwrap();

    let outcome = merge(&[
        input("correctness", "correctness.json"),
        input("security", "security.json"),
        input("perf", "perf.json"),
        MergeInput {
            label: "maintainability".into(),
            path: maint_ok,
        },
    ])
    .unwrap();
    assert!(outcome.findings.has_blocking_findings);
    assert!(outcome.findings.severity_counts.blocking >= 1);
    // 4 distinct axes contributed — sanity check the merge actually ran
    // over all of them rather than short-circuiting.
    assert!(outcome
        .findings
        .findings
        .iter()
        .any(|f| f.id.starts_with("F-maintainability-")));
}

/// LOC-42: a single input is ALSO the whole merge, so this is the
/// smallest possible reproduction of "one degraded axis must not strand
/// the call" — see `loc18_missing_axis_degrades_instead_of_stranding_the_whole_merge`
/// below for the exact 4-axis incident shape.
#[test]
fn it_missing_file_degrades_the_axis_instead_of_failing() {
    let outcome = merge(&[input("security", "does-not-exist.json")])
        .expect("a missing axis must degrade, never fail the whole merge");
    assert_eq!(outcome.degraded_axes, vec!["security".to_string()]);
    assert!(
        outcome
            .merge_log
            .iter()
            .any(|l| l.contains("security") && l.contains("does-not-exist.json")),
        "merge_log must name the axis and the path: {:?}",
        outcome.merge_log
    );
    let check = outcome
        .findings
        .checks
        .iter()
        .find(|c| c.id == "C-security-harness-gap")
        .expect("a synthetic harness-gap check must stand in for the degraded axis");
    assert_eq!(check.status, CheckStatus::Skip);
    assert!(check
        .harness_gap
        .as_deref()
        .is_some_and(|g| g.contains("does-not-exist.json")));
}

#[test]
fn it_bad_json_degrades_the_axis_instead_of_failing() {
    let ws = TempWorkspace::new("badjson");
    let dir = ws.path().to_path_buf();
    let bad = dir.join("bad.json");
    std::fs::write(&bad, "{ not json").unwrap();
    let outcome = merge(&[MergeInput {
        label: "perf".into(),
        path: bad,
    }])
    .expect("invalid JSON must degrade the axis, never fail the whole merge");
    assert_eq!(outcome.degraded_axes, vec!["perf".to_string()]);
    let check = outcome
        .findings
        .checks
        .iter()
        .find(|c| c.id == "C-perf-harness-gap")
        .expect("a synthetic harness-gap check must stand in for the degraded axis");
    assert_eq!(check.status, CheckStatus::Skip);
    assert!(check.harness_gap.is_some());
}

// Reproduces the exact LOC-18 incident: a `--label perf=<path>` whose
// file was never written (the review_perf axis replied `completed` with
// `outputs: {}` and `signals.has_harness_gap: true`, and no findings.json
// ever existed at the path the synthesis stage was told to merge).
// Before this fix, `merge` propagated `load`'s error for ANY input with
// `?`, which stranded the entire synthesis stage even though
// correctness/security/maintainability each produced a real, readable
// verdict. After the fix: Ok, a schema-valid findings.json, and `perf`
// named as the one degraded axis — never a crash.
#[test]
fn it_loc18_missing_axis_degrades_instead_of_stranding_the_whole_merge() {
    let outcome = merge(&[
        input("correctness", "correctness.json"),
        input("security", "security.json"),
        MergeInput {
            label: "perf".into(),
            path: fixture("does-not-exist.json"),
        },
        // Any schema-valid file works as the fourth "valid" axis for
        // this test's purpose — reusing security.json's content under a
        // different label rather than adding a redundant fixture file.
        input("maintainability", "security.json"),
    ])
    .expect("a missing axis must degrade, never strand the other three");

    assert_eq!(
        outcome.degraded_axes,
        vec!["perf".to_string()],
        "exactly the missing axis must be named as degraded"
    );
    assert!(
        outcome
            .merge_log
            .iter()
            .any(|l| l.contains("perf") && l.contains("does-not-exist.json")),
        "merge_log must name the degraded axis and the read error, not just that one exists: {:?}",
        outcome.merge_log
    );

    let harness_check = outcome
        .findings
        .checks
        .iter()
        .find(|c| c.id == "C-perf-harness-gap")
        .expect("a synthetic harness-gap check must stand in for the degraded axis");
    assert_eq!(harness_check.status, CheckStatus::Skip);
    assert!(
        harness_check
            .harness_gap
            .as_deref()
            .is_some_and(|g| g.contains("does-not-exist.json")),
        "harness_gap must cite the real read error: {:?}",
        harness_check.harness_gap
    );

    // The other three axes are untouched: their findings still made it through.
    assert!(outcome
        .findings
        .findings
        .iter()
        .any(|f| f.id.starts_with("F-correctness-")));

    // The produced document is itself schema-valid — never a malformed
    // "recovery" artifact that would just fail one step later.
    let text = serde_json::to_string(&outcome.findings).unwrap();
    parse(&text).expect("the merged output must itself validate against findings.schema.json");
}

#[test]
fn it_mismatched_severity_counts_errors_naming_the_entry() {
    let err = merge(&[input("maintainability", "maintainability-bad-counts.json")])
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("maintainability"),
        "error must name the axis: {err}"
    );
    assert!(
        err.contains("misreported"),
        "error must explain the count mismatch: {err}"
    );
}

#[test]
fn it_duplicate_finding_across_axes_collapses_to_one_with_max_severity_and_is_logged() {
    // perf.json's one finding is a same-(file,line,title) duplicate of one
    // of correctness.json's two findings (see fixtures).
    let outcome = merge(&[
        input("correctness", "correctness.json"),
        input("perf", "perf.json"),
    ])
    .unwrap();
    let dup_titles: Vec<&str> = outcome
        .findings
        .findings
        .iter()
        .map(|f| f.title.as_str())
        .collect();
    // Only ONE surviving finding for the duplicated (file, line, title).
    let dup_count = dup_titles
        .iter()
        .filter(|t| t.eq_ignore_ascii_case("n+1 query in the hot loop"))
        .count();
    assert_eq!(
        dup_count, 1,
        "duplicate must collapse to a single finding: {dup_titles:?}"
    );
    assert!(
        outcome.merge_log.iter().any(|l| l.contains("dedup:")),
        "the fold must be logged, never silent: {:?}",
        outcome.merge_log
    );
}

#[test]
fn references_follow_the_dedup_and_the_axis_prefix() {
    let dir = tempfile::tempdir().unwrap();
    let axis = |label: &str| {
        let shared = Finding {
            file: Some("a.rs".to_string()),
            line: Some(1),
            ..finding_of("F-1", Severity::Minor)
        };
        let other = Finding {
            related_ids: vec!["F-1".to_string()],
            title: format!("only {label}"),
            ..finding_of("F-2", Severity::Minor)
        };
        let entry = Findings {
            schema_version: 1,
            run_id: "r".to_string(),
            iter: 0,
            generated_at: "2026-01-01T00:00:00Z".to_string(),
            severity_counts: tally(&[shared.clone(), other.clone()]),
            has_blocking_findings: false,
            findings: vec![shared, other],
            checks: vec![Check {
                id: format!("C-{label}"),
                name: "n".to_string(),
                status: CheckStatus::Fail,
                harness_gap: None,
                evidence: Some("e".to_string()),
                finding_ids: vec!["F-1".to_string()],
            }],
            scores: BTreeMap::new(),
        };
        let path = dir.path().join(format!("{label}.json"));
        std::fs::write(&path, serde_json::to_string(&entry).unwrap()).unwrap();
        MergeInput {
            label: label.to_string(),
            path,
        }
    };
    let merged = merge(&[axis("one"), axis("two")]).unwrap().findings;
    let cited: Vec<_> = merged
        .checks
        .iter()
        .map(|c| c.finding_ids.clone())
        .collect();
    assert_eq!(cited, vec![vec!["F-one-1".to_string()]; 2]);
    let related: Vec<_> = merged
        .findings
        .iter()
        .filter(|f| !f.related_ids.is_empty())
        .map(|f| f.related_ids.clone())
        .collect();
    assert_eq!(related, vec![vec!["F-one-1".to_string()]; 2]);
}

#[test]
fn check_missing_harness_gap_on_skip_is_rejected_by_schema() {
    let bad = serde_json::json!({
        "schema_version": 1,
        "run_id": "r1",
        "iter": 0,
        "generated_at": "2026-01-01T00:00:00Z",
        "severity_counts": { "blocking": 0, "major": 0, "minor": 0, "info": 0 },
        "has_blocking_findings": false,
        "findings": [],
        "checks": [
            { "id": "C-diff-read", "name": "Read the diff", "status": "skip" }
        ]
    });
    let err = parse(&bad.to_string()).unwrap_err().to_string();
    assert!(
        err.contains("harness_gap") || err.contains("schema"),
        "a skip without harness_gap must be rejected by the schema: {err}"
    );
}

#[test]
fn a_merge_of_nothing_is_a_typed_error() {
    let error = merge(&[]).err().unwrap();
    assert!(error.downcast_ref::<FindingsError>().is_some());
    assert_eq!(error.to_string(), "findings merge needs at least one input");
}
