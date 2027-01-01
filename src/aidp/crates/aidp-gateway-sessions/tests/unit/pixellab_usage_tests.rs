use super::*;
use crate::run_costs::{balance_report, RunCosts};
use aidp_testkit::temp_workspace::TempWorkspace;
use serde_json::json;

fn aggregate_ticket(vault: Option<&Path>, key: &str) -> TicketPixellabUsage {
    RunCosts::open(vault).pixellab_of(key)
}

fn latest_balance(vault: Option<&Path>) -> Option<BalanceSnapshot> {
    RunCosts::open(vault).latest_balance()
}

fn write_usage(run_dir: &Path, stage: &str, body: Value) {
    let dir = run_dir.join(stage);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(USAGE_FILE), body.to_string()).unwrap();
}

/// Writes a usage file in a run directory shaped `<vault>/Pipelines/<repo>/<ticket>/<run>` and
/// records it on the run row, as the daemon does when a stage ends.
fn write_usage_run(vault: &Path, run_dir: &Path, stage: &str, body: Value) {
    write_usage(run_dir, stage, body);
    let run_id = run_dir.file_name().unwrap().to_string_lossy().into_owned();
    let ticket = run_dir
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let repo = run_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let state = json!({
        "run_id": run_id, "pipeline_id": "art-produce", "pipeline_path": "p.yaml",
        "workspace_root": vault, "run_dir": run_dir, "started_at": "2026-11-06T10:00:00Z",
        "repo": repo, "feature": ticket, "vault_root": vault, "stages": [],
    });
    let state = aidp_core::run::testing::seed_state_in(vault, &state.to_string()).unwrap();
    record_run(&state);
}

fn usage(before: f64, after: f64, generations: u32, at: &str) -> Value {
    json!({
        "balanceBefore": { "credits": before },
        "balanceAfter": { "credits": after },
        "generations": generations,
        "jobs": ["j1", "j2"],
        "recordedAt": at,
    })
}

#[test]
fn balance_amount_reads_numbers_keys_and_text() {
    assert_eq!(balance_amount(&json!(12.5)), Some(12.5));
    assert_eq!(balance_amount(&json!({ "credits": 7 })), Some(7.0));
    assert_eq!(
        balance_amount(&json!({ "Balance": { "usd": "3.25" } })),
        Some(3.25)
    );
    assert_eq!(
        balance_amount(&json!("Credits: $4.50 remaining")),
        Some(4.5)
    );
    assert_eq!(balance_amount(&json!({ "other": 1 })), None);
    assert_eq!(balance_amount(&json!(null)), None);
}

#[test]
fn a_run_sums_its_stages_and_spans_the_balance() {
    let vault = TempWorkspace::new("pixellab-run");
    let run_dir = vault.path().join("run-1");
    write_usage(
        &run_dir,
        "generate",
        usage(10.0, 8.0, 4, "2026-11-06T10:00:00Z"),
    );
    write_usage(
        &run_dir,
        "animate",
        usage(8.0, 5.5, 3, "2026-11-06T11:00:00Z"),
    );
    let run = summarize_run("run-1", &run_dir).usage;
    assert_eq!(run.generations, 7);
    assert_eq!(run.jobs, 4);
    assert_eq!(run.stages, 2);
    assert_eq!(run.balance_before, Some(10.0));
    assert_eq!(run.balance_after, Some(5.5));
    assert_eq!(run.spent, Some(4.5));
    assert_eq!(run.recorded_at.as_deref(), Some("2026-11-06T11:00:00Z"));
}

#[test]
fn a_run_without_usage_files_is_empty() {
    let vault = TempWorkspace::new("pixellab-empty");
    let run = summarize_run("run-0", vault.path()).usage;
    assert_eq!(run.stages, 0);
    assert_eq!(run.generations, 0);
}

#[test]
fn a_ticket_sums_its_runs() {
    let vault = TempWorkspace::new("pixellab-ticket");
    let feature = vault.path().join("Pipelines").join("game").join("GH-3");
    write_usage_run(
        vault.path(),
        &feature.join("run-a"),
        "generate",
        usage(10.0, 9.0, 4, "2026-11-06T10:00:00Z"),
    );
    write_usage_run(
        vault.path(),
        &feature.join("run-b"),
        "generate",
        usage(9.0, 6.0, 5, "2026-11-06T12:00:00Z"),
    );
    std::fs::create_dir_all(feature.join("run-c")).unwrap();
    let other = vault.path().join("Pipelines").join("game").join("GH-4");
    write_usage_run(
        vault.path(),
        &other.join("run-x"),
        "generate",
        usage(6.0, 1.0, 9, "2026-11-06T13:00:00Z"),
    );
    let ticket = aggregate_ticket(Some(vault.path()), "GH-3");
    assert_eq!(ticket.generations, 9);
    assert_eq!(ticket.runs.len(), 2);
    assert_eq!(ticket.runs[0].run_id, "run-b");
    assert_eq!(ticket.spent, 4.0);
}

#[test]
fn the_latest_balance_is_the_newest_after_balance_of_the_vault() {
    let vault = TempWorkspace::new("pixellab-balance");
    let game = vault.path().join("Pipelines").join("game");
    write_usage_run(
        vault.path(),
        &game.join("GH-3").join("run-a"),
        "generate",
        usage(10.0, 9.0, 1, "2026-11-06T10:00:00Z"),
    );
    write_usage_run(
        vault.path(),
        &game.join("GH-4").join("run-b"),
        "generate",
        usage(9.0, 6.5, 1, "2026-11-06T12:00:00Z"),
    );
    let balance = latest_balance(Some(vault.path())).expect("a balance");
    assert_eq!(balance.amount, Some(6.5));
    assert_eq!(balance.recorded_at, "2026-11-06T12:00:00Z");
    assert_eq!(balance.run_id, "run-b");
    assert_eq!(
        latest_balance(Some(vault.path())).unwrap().amount,
        Some(6.5)
    );
}

#[test]
fn no_usage_files_mean_no_balance() {
    let vault = TempWorkspace::new("pixellab-none");
    assert_eq!(latest_balance(Some(vault.path())), None);
}

#[test]
fn a_usage_file_with_only_a_before_balance_still_counts() {
    let vault = TempWorkspace::new("pixellab-before");
    let run_dir = vault
        .path()
        .join("Pipelines")
        .join("game")
        .join("GH-3")
        .join("run-a");
    write_usage_run(
        vault.path(),
        &run_dir,
        "generate",
        json!({ "balanceBefore": { "credits": 4 }, "generations": 0, "recordedAt": "2026-11-06T10:00:00Z" }),
    );
    assert_eq!(
        latest_balance(Some(vault.path())).unwrap().amount,
        Some(4.0)
    );
}

#[test]
fn the_balance_report_has_nulls_before_any_stage_recorded_one() {
    let vault = TempWorkspace::new("p5");

    let report = balance_report(Some(vault.path()));

    assert!(report["balance"].is_null());
    assert_eq!(report["belowReserve"], false);
}

#[test]
fn the_balance_report_compares_the_balance_with_the_reserve() {
    let vault = TempWorkspace::new("p5");
    aidp_tickets::testing::write_config(
        vault.path(),
        "budget:\n  pixellab:\n    min_reserve: 10\n",
    );
    write_usage_run(
        vault.path(),
        &vault.path().join("Pipelines/repo/GH-1/run-1"),
        "generate",
        usage(15.0, 6.0, 4, "2026-11-06T10:00:00Z"),
    );

    let report = balance_report(Some(vault.path()));

    assert_eq!(report["balance"], 6.0);
    assert_eq!(report["minReserve"], 10.0);
    assert_eq!(report["belowReserve"], true);
    assert_eq!(report["runId"], "run-1");
}

#[test]
fn a_text_balance_counts_the_subscription_generations_not_the_empty_credits() {
    let text = "credits: $0.00; generations_remaining: 1436.60; generations_used: 563.40; generations_total: 2000; subscription: active (Tier 1: Pixel Apprentice); generations_reset: 2026-12-05";
    assert_eq!(balance_amount(&json!(text)), Some(1436.6));
    assert_eq!(
        balance_amount(&json!("credits: $4.50; generations_remaining: 0.00")),
        Some(4.5)
    );
}

#[test]
fn a_stage_file_with_job_objects_and_fractional_generations_is_read() {
    let vault = TempWorkspace::new("pixellab-real");
    let run_dir = vault.path().join("run-1");
    let before = "credits: $0.00; generations_remaining: 1446.70; generations_total: 2000";
    let after = "credits: $0.00; generations_remaining: 1436.60; generations_total: 2000";
    write_usage(
        &run_dir,
        "generate_pixellab",
        json!({
            "balanceBefore": before,
            "balanceAfter": after,
            "generations": 10.1,
            "jobs": [
                { "id": "a", "tool": "edit_image_pro_flash", "status": "completed", "generations": 5 },
                { "id": "b", "tool": "reduce_colors", "status": "completed", "generations": 0.1 }
            ],
            "recordedAt": "2026-11-10T14:40:00Z",
        }),
    );
    let run = summarize_run("run-1", &run_dir).usage;
    assert_eq!(run.stages, 1);
    assert_eq!(run.generations, 10);
    assert_eq!(run.jobs, 2);
    assert_eq!(run.balance_before, Some(1446.7));
    assert_eq!(run.balance_after, Some(1436.6));
    assert!((run.spent.unwrap() - 10.1).abs() < 1e-6);
}

#[test]
fn the_backfill_reads_the_usage_files_of_unrecorded_runs_once() {
    let workspace = TempWorkspace::new("pixellab-backfill");
    let vault = workspace.path();
    let run_dir = vault.join("Pipelines/game/GH-7/20261106-100000-aaaa");
    write_usage(
        &run_dir,
        "art",
        usage(100.0, 90.0, 3, "2026-11-06T10:05:00Z"),
    );
    let state = json!({
        "run_id": "20261106-100000-aaaa", "pipeline_id": "art-produce", "pipeline_path": "p.yaml",
        "workspace_root": vault, "run_dir": run_dir, "started_at": "2026-11-06T10:00:00Z",
        "repo": "game", "feature": "GH-7", "vault_root": vault, "stages": [],
    });
    aidp_core::run::testing::seed_state_in(vault, &state.to_string()).unwrap();
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(vault).unwrap();

    assert_eq!(backfill_runs(&database).unwrap(), 1);
    let stored = aidp_core::run::find(&database, "20261106-100000-aaaa")
        .unwrap()
        .unwrap();
    let recorded: RunPixellabUsage = serde_json::from_str(&stored.pixellab.unwrap()).unwrap();
    assert_eq!(recorded.generations, 3);
    assert_eq!(recorded.spent, Some(10.0));
    write_usage(
        &run_dir,
        "art-2",
        usage(90.0, 80.0, 5, "2026-11-06T10:10:00Z"),
    );
    assert_eq!(
        backfill_runs(&database).unwrap(),
        0,
        "the marker stops a second pass"
    );
}
