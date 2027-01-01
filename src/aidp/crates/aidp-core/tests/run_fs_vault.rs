use aidp_core::models::enums::run_error::RunError;
use aidp_core::run::*;
use std::path::PathBuf;
use std::sync::Mutex;

mod common;
use common::ports::{init, reconcile};
use common::*;

static ENV_LOCK: Mutex<()> = Mutex::new(());

#[test]
fn init_writes_the_run_into_the_vault_not_the_repo() {
    let (_, ws, vault) = vault_fixture();
    let p = ws.join("pipe.yaml");
    std::fs::write(&p, VAULT_PIPE).unwrap();

    let st = init(
        &p,
        &ws,
        serde_json::json!({"target": "PIXEL-1234"}),
        Some(&vault),
    )
    .unwrap();

    assert_eq!(
        st.run_dir,
        vault
            .root
            .join("Pipelines")
            .join("cheat-alerts-service")
            .join("PIXEL-1234")
            .join(&st.run_id)
    );
    assert_eq!(
        st.repo.as_deref(),
        Some("cheat-alerts-service"),
        "repo comes from the git remote"
    );
    assert_eq!(st.feature.as_deref(), Some("PIXEL-1234"));
    assert_eq!(st.vault_root.as_ref(), Some(&vault.root));
    assert!(
        !ws.join(".aidp").join("pipelines").exists(),
        "the repo must stay clean of run artefacts"
    );
    let explore = st.stages.iter().find(|s| s.name == "explore").unwrap();
    assert_eq!(explore.stage_dir, st.ticket_root().join("explore"));
    let implement = st.stages.iter().find(|s| s.name == "implement").unwrap();
    assert_eq!(implement.stage_dir, st.run_dir.join("implement"));
}

fn files_under(root: &std::path::Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[test]
fn init_generates_no_note_and_no_state_file_in_the_vault() {
    let (_, ws, vault) = vault_fixture();
    let p = ws.join("pipe.yaml");
    std::fs::write(&p, VAULT_PIPE).unwrap();

    let st = init(
        &p,
        &ws,
        serde_json::json!({"target": "PIXEL-1234"}),
        Some(&vault),
    )
    .unwrap();

    let pipelines = vault.root.join("Pipelines");
    let files: Vec<String> = files_under(&pipelines)
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        files,
        vec!["effective-pipeline.yaml".to_string()],
        "{files:?}"
    );
    assert!(!st.run_dir.join("run-state.json").exists());
    let loaded = aidp_core::run::load_in(Some(&vault), &ws, &st.run_id).unwrap();
    assert_eq!(loaded.run_id, st.run_id);
    assert_eq!(loaded.repo.as_deref(), Some("cheat-alerts-service"));
    assert_eq!(loaded.feature.as_deref(), Some("PIXEL-1234"));
}

#[test]
fn reconcile_folds_agent_prose_into_the_stored_stage() {
    let (_, ws, vault) = vault_fixture();
    let p = ws.join("pipe.yaml");
    std::fs::write(&p, VAULT_PIPE).unwrap();
    let mut st = init(
        &p,
        &ws,
        serde_json::json!({"target": "PIXEL-9"}),
        Some(&vault),
    )
    .unwrap();
    let impl_dir = st.run_dir.join("implement");
    std::fs::create_dir_all(&impl_dir).unwrap();
    let changed = impl_dir
        .join("changed-files.json")
        .to_string_lossy()
        .into_owned();

    aidp_core::run::save(&st).unwrap();
    reconcile(
        &mut st,
        &serde_json::json!({
            "status": "done",
            "results": {
                "implement": {
                    "status": "completed",
                    "summary": "Added the handler and its tests.",
                    "follow_ups": ["Ask the data team about retention."],
                    "outputs": { "changed": changed },
                    "metrics": { "tokens_used": 4242 }
                }
            }
        }),
    )
    .unwrap();

    let stage = st.stages.iter().find(|s| s.name == "implement").unwrap();
    assert_eq!(
        stage.summary.as_deref(),
        Some("Added the handler and its tests.")
    );
    assert_eq!(
        stage.follow_ups,
        vec!["Ask the data team about retention.".to_string()]
    );

    let stored = aidp_core::run::load_in(Some(&vault), &ws, &st.run_id).unwrap();
    let stored_stage = stored
        .stages
        .iter()
        .find(|s| s.name == "implement")
        .unwrap();
    assert_eq!(stored_stage.tokens_used, Some(4242));
    assert!(!st.run_dir.join("implement").join("_implement.md").exists());
}

#[test]
fn no_vault_keeps_the_legacy_layout_and_writes_no_notes() {
    let (_, ws, _vault) = vault_fixture();
    let p = ws.join("pipe.yaml");
    std::fs::write(&p, VAULT_PIPE).unwrap();

    let st = init(&p, &ws, serde_json::json!({"target": "PIXEL-7"}), None).unwrap();

    assert_eq!(
        st.run_dir,
        ws.join(".aidp/pipelines").join("PIXEL-7").join(&st.run_id)
    );
    assert!(st.vault_root.is_none());
    assert!(
        !st.run_dir.join(format!("_{}.md", st.run_id)).exists(),
        "no notes without a vault"
    );
}

const SNAPSHOT_PIPE: &str = r#"
version: 5
id: loc44-knowledge-snapshot
stages:
  - name: discover
    agent: analyzer
  - name: knowledge_sync
    agent: documenter
    knowledge: true
    needs: [discover]
"#;

#[test]
fn knowledge_snapshot_keeps_an_unrelated_readers_prompt_identical_across_a_knowledge_write() {
    let ws = scratch_dir();
    std::fs::create_dir_all(&ws).unwrap();
    let p = ws.join("pipe.yaml");
    std::fs::write(&p, SNAPSHOT_PIPE).unwrap();

    let mut st = init(&p, &ws, serde_json::json!({}), None).unwrap();
    let kdir = st.knowledge_dir();
    std::fs::create_dir_all(&kdir).unwrap();
    std::fs::write(kdir.join("overview.md"), "# Overview\n").unwrap();

    ensure_knowledge_snapshot(&mut st).unwrap();
    let p1 = aidp_core::prompt::build_prompt_text(
        &aidp_core::pipeline::load(&st.pipeline_path).unwrap(),
        &st,
        "discover",
    )
    .unwrap();
    assert!(
        p1.contains("overview.md"),
        "sanity: the reader's prompt must list the note that existed at snapshot time:\n{p1}"
    );

    std::fs::write(kdir.join("operations.md"), "# Operations\n").unwrap();

    ensure_knowledge_snapshot(&mut st).unwrap();
    let p2 = aidp_core::prompt::build_prompt_text(
        &aidp_core::pipeline::load(&st.pipeline_path).unwrap(),
        &st,
        "discover",
    )
    .unwrap();

    assert_eq!(
        p1, p2,
        "an unrelated reader's prompt (and therefore its Workflow cache key) must not \
             change just because knowledge_sync wrote to the base between two emits of the \
             same run — resume would re-run `discover` instead of replaying it from cache"
    );
    assert!(
        !p2.contains("operations.md"),
        "the frozen snapshot must not surface a note written after it was captured:\n{p2}"
    );

    let mut unsnapshotted = st.clone();
    unsnapshotted.knowledge_snapshot = None;
    let live = aidp_core::prompt::build_prompt_text(
        &aidp_core::pipeline::load(&unsnapshotted.pipeline_path).unwrap(),
        &unsnapshotted,
        "discover",
    )
    .unwrap();
    assert!(
        live.contains("operations.md"),
        "a live (unsnapshotted) read must see the new note — otherwise this test cannot \
             tell a fixed prompt.rs from a prompt.rs that never wrote anything to disk:\n{live}"
    );
}

#[test]
fn knowledge_writer_section_keeps_its_frozen_decision_across_a_note_write() {
    let ws = scratch_dir();
    std::fs::create_dir_all(&ws).unwrap();
    let p = ws.join("pipe.yaml");
    std::fs::write(&p, SNAPSHOT_PIPE).unwrap();

    let mut st = init(
        &p,
        &ws,
        serde_json::json!({"feature": "Auto-exclusion temporaire du joueur"}),
        None,
    )
    .unwrap();
    let features_dir = aidp_core::knowledge::features_dir(&st.knowledge_dir());
    std::fs::create_dir_all(&features_dir).unwrap();

    ensure_knowledge_snapshot(&mut st).unwrap();
    let p1 = aidp_core::prompt::build_prompt_text(
        &aidp_core::pipeline::load(&st.pipeline_path).unwrap(),
        &st,
        "knowledge_sync",
    )
    .unwrap();
    assert!(
        p1.contains("this is a NEW feature"),
        "with no matching note yet, the writer must be told to create one:
{p1}"
    );

    std::fs::write(
        features_dir.join("auto-exclusion-temporaire.md"),
        "---
aidp: knowledge-feature
feature: Auto-exclusion temporaire du joueur
slug: auto-exclusion-temporaire
status: active
---

# Auto-exclusion temporaire
",
    )
    .unwrap();

    ensure_knowledge_snapshot(&mut st).unwrap();
    let p2 = aidp_core::prompt::build_prompt_text(
        &aidp_core::pipeline::load(&st.pipeline_path).unwrap(),
        &st,
        "knowledge_sync",
    )
    .unwrap();
    assert_eq!(
            p1, p2,
            "the writer's prompt (its Workflow cache key) must not change once it has written              the note it resolved — resume would re-run it, and `plan` after it"
        );

    let mut unsnapshotted = st.clone();
    unsnapshotted.knowledge_snapshot = None;
    let live = aidp_core::prompt::build_prompt_text(
        &aidp_core::pipeline::load(&unsnapshotted.pipeline_path).unwrap(),
        &unsnapshotted,
        "knowledge_sync",
    )
    .unwrap();
    assert!(
        live.contains("EXISTING feature"),
        "a live read must resolve the note just written:
{live}"
    );
}

/// An unreadable legacy `run-state.json` is reported by the import and never loads.
#[test]
fn an_unreadable_legacy_run_state_is_counted_by_the_import_and_does_not_load() {
    let dir = scratch_dir();
    let run_id = "20260101-000000-badj";
    let run_dir = dir.join(".aidp/pipelines").join(run_id);
    std::fs::create_dir_all(&run_dir).unwrap();
    let state_path = run_dir.join("run-state.json");
    std::fs::write(&state_path, "{ not valid json").unwrap();

    let error = load_in(None, &dir, run_id).expect_err("an unreadable run state must not load");
    assert!(
        error
            .downcast_ref::<RunError>()
            .is_some_and(|inner| matches!(inner, RunError::NotFound(_))),
        "{error:#}"
    );
    let database = database_for(None, &dir).unwrap();
    let report = import_report(&database, &dir.join(".aidp/pipelines"))
        .unwrap()
        .expect("the import ran");
    assert_eq!(report.runs, 0);
    assert_eq!(report.unreadable.len(), 1);
    assert!(report.unreadable[0].path.ends_with("run-state.json"));
    assert_eq!(
        std::fs::read_to_string(&state_path).unwrap(),
        "{ not valid json"
    );
}

#[test]
fn load_in_with_no_vault_ignores_aidp_vault_entirely() {
    let _guard = ENV_LOCK.lock().unwrap();
    let ws = scratch_dir();
    std::fs::create_dir_all(&ws).unwrap();
    let trap = scratch_dir().join("vault-trap");

    let prev = std::env::var_os("AIDP_VAULT");
    std::env::set_var("AIDP_VAULT", &trap);

    let p = ws.join("pipe.yaml");
    std::fs::write(&p, GROUPED).unwrap();
    let st = init(&p, &ws, serde_json::json!({"target": "PIXEL-5"}), None).unwrap();

    assert_eq!(
        st.run_dir,
        ws.join(".aidp/pipelines").join("PIXEL-5").join(&st.run_id)
    );
    assert_eq!(
        run_dir_for_in(None, &ws, &st.run_id).unwrap(),
        st.run_dir,
        "a legacy lookup must resolve without consulting AIDP_VAULT"
    );
    assert_eq!(load_in(None, &ws, &st.run_id).unwrap().run_id, st.run_id);
    assert!(
        !trap.exists(),
        "the vault named by AIDP_VAULT must never be created by a legacy-only lookup"
    );

    match prev {
        Some(v) => std::env::set_var("AIDP_VAULT", v),
        None => std::env::remove_var("AIDP_VAULT"),
    }
}

#[test]
fn save_state_writes_run_state_json_and_no_notes() {
    let (_, ws, vault) = vault_fixture();
    let p = ws.join("pipe.yaml");
    std::fs::write(&p, VAULT_PIPE).unwrap();
    let st = init(
        &p,
        &ws,
        serde_json::json!({"target": "PIXEL-3"}),
        Some(&vault),
    )
    .unwrap();

    let before: Vec<PathBuf> = std::fs::read_dir(&st.run_dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();

    aidp_core::run::save(&st).unwrap();

    assert!(
        !st.run_dir.join("run-state.json").exists(),
        "save writes the database, not run-state.json"
    );
    let after: Vec<PathBuf> = std::fs::read_dir(&st.run_dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md"))
        .collect();
    assert_eq!(before, after, "save must create no note");
}
