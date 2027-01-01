#[test]
fn load_refuses_oversized_plan() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("plan.json");
    std::fs::write(&f, vec![b' '; (super::MAX_PLAN_BYTES + 1) as usize]).unwrap();
    let err = super::load(&f).unwrap_err().to_string();
    assert!(err.contains("1048576"), "{err}");
}

#[test]
fn load_small_plan_is_not_refused_for_size() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("plan.json");
    std::fs::write(&f, "{}").unwrap();
    if let Err(e) = super::load(&f) {
        assert!(!e.to_string().contains("byte limit"), "{e}");
    }
}

use super::*;

#[test]
fn a_need_listed_twice_is_not_a_cycle() {
    let text = plan_json(&format!(
        "{},{}",
        task("T1", "code", &[], &["src/a.cs"]),
        task("T2", "code", &["T1", "T1"], &["src/b.cs"])
    ));
    let s = schedule(&parse(&text).unwrap(), 4, &[]).unwrap();
    assert_eq!(
        s.waves,
        vec![vec!["T1".to_string()], vec!["T2".to_string()]]
    );
}

fn plan_json(tasks: &str) -> String {
    format!(r#"{{"schema":"aidp-plan.v1","summary":"s","tasks":[{tasks}]}}"#)
}

fn task(id: &str, kind: &str, needs: &[&str], files: &[&str]) -> String {
    format!(
        r#"{{"id":"{id}","title":"t {id}","kind":"{kind}","prompt":"do {id}","needs":{},"files":{}}}"#,
        serde_json::to_string(needs).unwrap(),
        serde_json::to_string(files).unwrap()
    )
}

#[test]
fn parses_and_schedules_a_linear_chain() {
    let text = plan_json(&format!(
        "{},{}",
        task("T1", "code", &[], &["src/a.cs"]),
        task("T2", "tests", &["T1"], &["tests/a.tests.cs"])
    ));
    let plan = parse(&text).unwrap();
    let s = schedule(&plan, 4, &[]).unwrap();
    assert_eq!(s.tasks.len(), 2);
    assert_eq!(
        s.waves,
        vec![vec!["T1".to_string()], vec!["T2".to_string()]]
    );
    assert_eq!(s.task("T2").unwrap().deps, vec!["T1".to_string()]);
    assert!(s.serializations.is_empty());
    assert_eq!(s.width, 1);
    assert_eq!(s.effective_parallel(), 1);
}

#[test]
fn independent_tasks_share_a_wave() {
    let text = plan_json(&format!(
        "{},{},{}",
        task("T1", "code", &[], &["src/a.cs"]),
        task("T2", "code", &[], &["src/b.cs"]),
        task("T3", "code", &[], &["src/c.cs"])
    ));
    let s = schedule(&parse(&text).unwrap(), 4, &[]).unwrap();
    assert_eq!(s.waves.len(), 1, "no deps → one wave: {:?}", s.waves);
    assert_eq!(s.width, 3);
    assert_eq!(s.effective_parallel(), 3);
    // A cap below the width bounds concurrency without changing the graph.
    let s2 = schedule(&parse(&text).unwrap(), 2, &[]).unwrap();
    assert_eq!(s2.waves.len(), 1);
    assert_eq!(s2.effective_parallel(), 2);
}

// The whole point of `files`: two concurrent writers of one file are ordered
// by aidp, and the decision is recorded rather than silently applied.
#[test]
fn overlapping_write_sets_are_serialized_and_recorded() {
    let text = plan_json(&format!(
        "{},{}",
        task("T1", "code", &[], &["src/Shared.cs", "src/a.cs"]),
        task("T2", "code", &[], &["src/shared.cs", "src/b.cs"])
    ));
    let s = schedule(&parse(&text).unwrap(), 4, &[]).unwrap();
    // C9 (Lot 3, Capitalisation): this ordering was inserted purely because
    // of the shared write set — neither task declared `needs` — so it must
    // land on `mutex_after`, never on the semantic `deps` a `blocked`/
    // `failed` upstream propagates through.
    assert!(
        s.task("T2").unwrap().deps.is_empty(),
        "no `needs` declared: deps must stay empty"
    );
    assert_eq!(
        s.task("T2").unwrap().mutex_after,
        vec!["T1".to_string()],
        "T2 must still wait for T1"
    );
    assert_eq!(s.waves.len(), 2, "the conflict costs one wave");
    assert_eq!(
        s.serializations,
        vec![Serialization {
            before: "T1".into(),
            after: "T2".into(),
            // Case-insensitive match, reported with the earlier task's spelling.
            files: vec!["src/Shared.cs".into()],
        }]
    );
}

// C9 (Lot 3, Capitalisation): the split between `deps` (declared) and
// `mutex_after` (file-lock only) must not change what the scheduler
// actually does — waves and topological order are byte-for-byte identical
// to what this same two-task, no-`needs` scenario produced before the
// split (see `overlapping_write_sets_are_serialized_and_recorded` above).
// That identity, not just the new field's value, is the non-regression
// guarantee this chantier exists to prove.
#[test]
fn mutex_edges_are_not_declared_dependencies() {
    let text = plan_json(&format!(
        "{},{}",
        task("T1", "code", &[], &["a.cs"]),
        task("T2", "code", &[], &["a.cs"])
    ));
    let s = schedule(&parse(&text).unwrap(), 4, &[]).unwrap();
    assert!(
        s.task("T1").unwrap().deps.is_empty(),
        "no declared needs → deps must be empty"
    );
    assert!(
        s.task("T2").unwrap().deps.is_empty(),
        "a file-lock ordering must never leak into `deps`: {:?}",
        s.task("T2").unwrap().deps
    );
    assert!(
        s.task("T1").unwrap().mutex_after.is_empty(),
        "T1 has no predecessor to wait for"
    );
    assert_eq!(
        s.task("T2").unwrap().mutex_after,
        vec!["T1".to_string()],
        "the write conflict must still be recorded, just on the right field"
    );
    // Non-regression: wave placement...
    assert_eq!(
        s.waves,
        vec![vec!["T1".to_string()], vec!["T2".to_string()]],
        "the split must not change wave placement"
    );
    // ...and the topological order the emitter walks tasks in.
    assert_eq!(
        s.tasks
            .iter()
            .map(|t| t.task.id.clone())
            .collect::<Vec<_>>(),
        vec!["T1".to_string(), "T2".to_string()],
        "the split must not change topological order"
    );
}

// An already-ordered pair pays nothing, and a conflict edge is never
// inserted against an existing path (that would create a cycle).
#[test]
fn existing_order_is_respected_both_ways() {
    // T2 needs T1 and they share a file → no extra edge, no serialization.
    let text = plan_json(&format!(
        "{},{}",
        task("T1", "code", &[], &["src/a.cs"]),
        task("T2", "code", &["T1"], &["src/a.cs"])
    ));
    let s = schedule(&parse(&text).unwrap(), 4, &[]).unwrap();
    assert!(
        s.serializations.is_empty(),
        "declared order already covers it"
    );
    assert_eq!(s.task("T2").unwrap().deps, vec!["T1".to_string()]);

    // Backwards declared order (T1 needs T2) + a shared file: the edge must
    // stay T2 → T1, never both.
    let back = plan_json(&format!(
        "{},{}",
        task("T1", "code", &["T2"], &["src/a.cs"]),
        task("T2", "code", &[], &["src/a.cs"])
    ));
    let s2 = schedule(&parse(&back).unwrap(), 4, &[]).unwrap();
    assert!(s2.serializations.is_empty());
    assert_eq!(s2.task("T1").unwrap().deps, vec!["T2".to_string()]);
    assert_eq!(s2.tasks[0].task.id, "T2", "topo order must put T2 first");
}

// Transitive orderings count as ordered: T1 → T2 → T3 means T1/T3 need no
// conflict edge even when they write the same file.
#[test]
fn transitive_order_counts_as_ordered() {
    let text = plan_json(&format!(
        "{},{},{}",
        task("T1", "code", &[], &["src/a.cs"]),
        task("T2", "code", &["T1"], &["src/b.cs"]),
        task("T3", "code", &["T2"], &["src/a.cs"])
    ));
    let s = schedule(&parse(&text).unwrap(), 4, &[]).unwrap();
    assert!(
        s.serializations.is_empty(),
        "T1..T3 already ordered: {:?}",
        s.serializations
    );
    assert_eq!(s.waves.len(), 3);
}

// shared_files belong to the merge step: claiming one does not serialize
// every claimant, it just warns and drops the claim.
#[test]
fn shared_files_are_not_owned_by_tasks() {
    let text = format!(
        r#"{{"schema":"aidp-plan.v1","shared_files":["src/Program.cs"],"tasks":[{},{}]}}"#,
        task("T1", "code", &[], &["src/Program.cs", "src/a.cs"]),
        task("T2", "code", &[], &["src/Program.cs", "src/b.cs"])
    );
    let s = schedule(&parse(&text).unwrap(), 4, &[]).unwrap();
    assert!(
        s.serializations.is_empty(),
        "a shared file must not serialize tasks"
    );
    assert_eq!(s.waves.len(), 1, "both tasks stay concurrent");
    assert_eq!(
        s.warnings.len(),
        2,
        "both claims are reported: {:?}",
        s.warnings
    );
    assert!(s.warnings[0].contains("shared_files"));
}

#[test]
fn kinds_filter_claims_a_subset() {
    let text = plan_json(&format!(
        "{},{}",
        task("T1", "code", &[], &["src/a.cs"]),
        task("T2", "tests", &["T1"], &["tests/a.cs"])
    ));
    let plan = parse(&text).unwrap();
    let code = schedule(&plan, 4, &["code".into()]).unwrap();
    assert_eq!(code.tasks.len(), 1);
    let tests = schedule(&plan, 4, &["tests".into()]).unwrap();
    assert_eq!(tests.tasks.len(), 1);
    // T2's cross-stage dep can't be enforced inside the tests stage — warned.
    assert!(
        tests.warnings.iter().any(|w| w.contains("does not claim")),
        "cross-kind dependency must be surfaced: {:?}",
        tests.warnings
    );
    // A filter that matches nothing is an error, never an empty stage.
    assert!(schedule(&plan, 4, &["docs".into()]).is_err());
}

#[test]
fn rejects_bad_plans_with_actionable_errors() {
    // Missing required field (`files`).
    let e = parse(r#"{"tasks":[{"id":"T1","title":"t","kind":"code","prompt":"p"}]}"#)
        .unwrap_err()
        .to_string();
    assert!(e.contains("files"), "must name the missing field: {e}");

    // Empty task list.
    assert!(parse(r#"{"tasks":[]}"#).is_err());

    // Duplicate ids.
    let dup = plan_json(&format!(
        "{},{}",
        task("T1", "code", &[], &["a"]),
        task("T1", "code", &[], &["b"])
    ));
    let e = parse(&dup).unwrap_err().to_string();
    assert!(e.contains("duplicate task id"), "got: {e}");

    // Unknown dependency.
    let unknown = plan_json(&task("T1", "code", &["TX"], &["a"]));
    let e = parse(&unknown).unwrap_err().to_string();
    assert!(e.contains("unknown task `TX`"), "got: {e}");

    // Cycle.
    let cyc = plan_json(&format!(
        "{},{}",
        task("T1", "code", &["T2"], &["a"]),
        task("T2", "code", &["T1"], &["b"])
    ));
    let e = parse(&cyc).unwrap_err().to_string();
    assert!(e.contains("cycle"), "got: {e}");

    // Wrong schema marker.
    let e = parse(r#"{"schema":"aidp-plan.v9","tasks":[]}"#)
        .unwrap_err()
        .to_string();
    assert!(!e.is_empty());

    // Not JSON at all.
    assert!(parse("# Plan\n\n1. do the thing").is_err());
}

#[test]
fn to_state_snapshots_the_schedule() {
    let text = plan_json(&format!(
        "{},{}",
        task("T1", "code", &[], &["src/a.cs"]),
        task("T2", "tests", &["T1"], &["tests/a.cs"])
    ));
    let s = schedule(&parse(&text).unwrap(), 3, &[]).unwrap();
    let st = s.to_state("implement", Path::new("/ws/plan/plan.json"));
    assert_eq!(st.stage, "implement");
    assert_eq!(st.max_parallel, 3);
    assert_eq!(st.tasks.len(), 2);
    assert!(st.tasks.iter().all(|t| t.status == TaskStatus::Pending));
    assert_eq!(st.waves.len(), 2);
}

#[test]
fn an_unknown_task_kind_survives_and_prints_as_written() {
    let kind = crate::models::enums::task_kind::TaskKind::from("ui");
    assert_eq!(serde_json::to_value(&kind).unwrap(), "ui");
    assert_eq!(format!("{kind} {kind:?}"), "ui \"ui\"");
}
