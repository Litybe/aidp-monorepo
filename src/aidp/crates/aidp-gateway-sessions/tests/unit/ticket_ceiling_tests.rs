use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use serde_json::json;

const KEY: &str = "GH-12";

fn session(id: &str, ticket: &str, tokens: u64) -> SessionRecord {
    serde_json::from_value(json!({
        "id": id,
        "projectId": "p",
        "projectName": "P",
        "cwd": "/tmp",
        "engine": "v7",
        "templateId": "dev-unity",
        "prompt": "x",
        "permissionMode": "open",
        "status": "done",
        "startedAt": "2026-11-06T10:00:00Z",
        "origin": { "kind": "flow", "ref": ticket, "label": "implement" },
        "usage": { "input": tokens, "output": 0, "cacheRead": 0, "cacheCreate": 0 },
    }))
    .unwrap()
}

fn vault_with(config: &str) -> TempWorkspace {
    let vault = TempWorkspace::new("p5");
    aidp_tickets::testing::write_config(vault.path(), config);
    vault
}

const SMALL_CODE_CEILING: &str = "budget:\n  per_ticket:\n    code: 1000\n";

#[test]
fn a_ticket_within_its_ceiling_is_not_held() {
    let vault = vault_with(SMALL_CODE_CEILING);
    let records = vec![session("s1", KEY, 400)];

    assert_eq!(exceeded(Some(vault.path()), KEY, &records), None);
}

#[test]
fn a_ticket_past_its_token_ceiling_is_held_with_the_question() {
    let vault = vault_with(SMALL_CODE_CEILING);
    let records = vec![session("s1", KEY, 600), session("s2", KEY, 600)];

    let hit = exceeded(Some(vault.path()), KEY, &records).expect("a hit");

    assert_eq!((hit.used, hit.limit), (1200, 1000));
    assert!(hit.prompt.contains("Continuer ?"));
    assert!(hit.prompt.contains(KEY));
}

#[test]
fn the_sessions_of_other_tickets_do_not_count() {
    let vault = vault_with(SMALL_CODE_CEILING);
    let records = vec![session("s1", KEY, 400), session("s2", "GH-13", 5000)];

    assert_eq!(exceeded(Some(vault.path()), KEY, &records), None);
}

#[test]
fn approving_raises_the_ceiling_of_that_ticket_only() {
    let vault = vault_with(SMALL_CODE_CEILING);
    let records = vec![session("s1", KEY, 1200), session("s2", "GH-13", 1200)];

    raise(Some(vault.path()), KEY, &records).unwrap();

    assert_eq!(exceeded(Some(vault.path()), KEY, &records), None);
    assert!(exceeded(Some(vault.path()), "GH-13", &records).is_some());
}

#[test]
fn a_raised_ceiling_holds_again_after_one_more_allowance() {
    let vault = vault_with(SMALL_CODE_CEILING);
    raise(Some(vault.path()), KEY, &[session("s1", KEY, 1200)]).unwrap();

    let records = vec![session("s1", KEY, 1200), session("s2", KEY, 1100)];

    let hit = exceeded(Some(vault.path()), KEY, &records).expect("a hit");
    assert_eq!(hit.limit, 2200);
}

#[test]
fn a_zero_ceiling_never_holds() {
    let vault = vault_with("budget:\n  per_ticket:\n    code: 0\n");

    assert_eq!(
        exceeded(Some(vault.path()), KEY, &[session("s1", KEY, 9_000_000)]),
        None
    );
}

#[test]
fn the_generations_of_a_ticket_are_capped() {
    let vault = vault_with("budget:\n  pixellab:\n    per_ticket: 3\n");
    let stage = vault
        .path()
        .join("Pipelines/repo")
        .join(KEY)
        .join("run-1/generate");
    std::fs::create_dir_all(&stage).unwrap();
    std::fs::write(
        stage.join("pixellab-usage.json"),
        json!({ "generations": 4, "jobs": [], "recordedAt": "2026-11-06T10:00:00Z" }).to_string(),
    )
    .unwrap();
    let run_dir = stage.parent().unwrap().to_path_buf();
    let state = json!({
        "run_id": "run-1", "pipeline_id": "art-produce", "pipeline_path": "p.yaml",
        "workspace_root": vault.path(), "run_dir": run_dir, "started_at": "2026-11-06T10:00:00Z",
        "repo": "repo", "feature": KEY, "stages": [],
    });
    let state = aidp_core::run::testing::seed_state_in(vault.path(), &state.to_string()).unwrap();
    crate::pixellab_usage::record_run(&state);

    let hit = exceeded(Some(vault.path()), KEY, &[]).expect("a hit");

    assert_eq!((hit.used, hit.limit), (4, 3));
}

#[test]
fn the_report_shows_the_limit_the_use_and_the_raise() {
    let vault = vault_with(SMALL_CODE_CEILING);
    let records = vec![session("s1", KEY, 1200)];
    raise(Some(vault.path()), KEY, &records).unwrap();

    let (budget, pixellab) = report(vault.path(), KEY, &records);

    assert_eq!(
        serde_json::to_string(&budget).unwrap(),
        r#"{"exceeded":false,"limitTokens":2200,"raisedTo":2200,"usedTokens":1200}"#
    );
    assert_eq!(pixellab.generations, 0);
}

#[test]
fn an_unreadable_ceilings_document_is_refused_and_kept() {
    let vault = vault_with(SMALL_CODE_CEILING);
    let key = aidp_tickets::models::constants::state_keys::META_TICKET_CEILINGS;
    aidp_tickets::state_access::save_document(vault.path(), key, &"broken").unwrap();

    assert!(raise(Some(vault.path()), KEY, &[session("s1", KEY, 1200)]).is_err());

    let kept: Option<String> =
        aidp_tickets::state_access::load_document(vault.path(), key).unwrap();
    assert_eq!(kept.as_deref(), Some("broken"));
}
