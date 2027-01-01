use super::*;
use aidp_memory::models::enums::via::Via;
use aidp_testkit::fake_embedder::FakeEmbedder;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::fs;

const PROPOSALS: &str = r#"{ "proposals": [
  { "kind": "lesson", "title": "Rigidbody in FixedUpdate", "text": "Set velocity in FixedUpdate.",
    "refs": [ { "type": "issue", "id": "GH-1" } ], "confidence": 0.9 } ] }"#;

const LEGACY_PROPOSALS: &str = r#"{ "proposals": [ { "type": "feedback", "title": "Meta copie", "body": "Verifier le nom." } ] }"#;

fn hub(state: &TempWorkspace) -> Arc<MemoryHub> {
    MemoryHub::new(state.path(), Path::new(""), Arc::new(Bus::new()))
}

fn project() -> ProjectRef {
    ProjectRef {
        key: "demo".to_string(),
        root: PathBuf::from("."),
    }
}

fn facts(run_dir: &Path) -> RunFacts {
    RunFacts {
        run_id: "run-1".to_string(),
        run_dir: run_dir.to_path_buf(),
        issue: Some("GH-7".to_string()),
        pr: Some(12),
    }
}

fn write_proposals(run: &TempWorkspace, stage: &str, content: &str) {
    let dir = run.path().join(stage);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(PROPOSALS_FILE), content).unwrap();
}

#[test]
fn ingestion_completes_refs_and_is_idempotent() {
    let state = TempWorkspace::new("mem-state");
    let run = TempWorkspace::new("mem-run");
    write_proposals(&run, "03-review", PROPOSALS);
    let hub = hub(&state);
    let events = hub.bus.subscribe();

    let first = hub.ingest_run(&project(), &facts(run.path())).unwrap();
    assert_eq!((first.files, first.created), (1, 1));
    let again = hub.ingest_run(&project(), &facts(run.path())).unwrap();
    assert_eq!(again.files, 0);

    let store = hub.store().unwrap();
    let all = MemoryManager::new(&store)
        .list("demo", &Default::default())
        .unwrap();
    assert_eq!(all.len(), 1);
    let kinds: Vec<(String, String)> = all[0]
        .refs
        .iter()
        .map(|r| (r.ref_type.as_str().to_string(), r.id.clone()))
        .collect();
    for wanted in [
        ("issue", "GH-1"),
        ("issue", "GH-7"),
        ("pr", "12"),
        ("run", "run-1"),
    ] {
        assert!(
            kinds.contains(&(wanted.0.to_string(), wanted.1.to_string())),
            "{wanted:?}"
        );
    }
    let event = events.try_recv().unwrap();
    assert_eq!(event["type"], EVENT_MEMORY_PROPOSED);
    assert_eq!(event["data"]["created"], 1);
    assert!(events.try_recv().is_err(), "one event for one ingestion");
}

#[test]
fn a_refused_file_is_reported_not_raised_and_retried() {
    let state = TempWorkspace::new("mem-state");
    let run = TempWorkspace::new("mem-run");
    write_proposals(&run, "a", "{ not json");
    write_proposals(&run, "b", PROPOSALS);
    let hub = hub(&state);
    let report = hub.ingest_run(&project(), &facts(run.path())).unwrap();
    assert_eq!(
        (report.files, report.created, report.rejected.len()),
        (2, 1, 1)
    );
    let refused = Path::new(&report.rejected[0].file);
    assert!(
        refused.starts_with(run.path()) && refused.is_file(),
        "{}",
        refused.display()
    );
    let retry = hub.ingest_run(&project(), &facts(run.path())).unwrap();
    assert_eq!(
        (retry.files, retry.created, retry.rejected.len()),
        (1, 0, 1)
    );
}

#[test]
fn an_undocumented_shape_reaches_the_store_with_the_run_refs() {
    let state = TempWorkspace::new("mem-state");
    let run = TempWorkspace::new("mem-run");
    write_proposals(&run, "a", LEGACY_PROPOSALS);
    let hub = hub(&state);
    let report = hub.ingest_run(&project(), &facts(run.path())).unwrap();
    assert_eq!((report.created, report.rejected.len()), (1, 0));
    let store = hub.store().unwrap();
    let memory = MemoryManager::new(&store)
        .list("demo", &Default::default())
        .unwrap()
        .remove(0);
    assert_eq!(memory.refs.len(), 3);
}

#[test]
fn a_changed_file_is_ingested_again() {
    let state = TempWorkspace::new("mem-state");
    let run = TempWorkspace::new("mem-run");
    write_proposals(&run, "a", PROPOSALS);
    let hub = hub(&state);
    hub.ingest_run(&project(), &facts(run.path())).unwrap();
    write_proposals(
        &run,
        "a",
        &PROPOSALS.replace("Rigidbody in FixedUpdate", "Cache GetComponent in Awake"),
    );
    assert_eq!(
        hub.ingest_run(&project(), &facts(run.path()))
            .unwrap()
            .files,
        1
    );
}

#[test]
fn an_unreadable_ledger_ingests_nothing_and_is_left_untouched() {
    let state = TempWorkspace::new("mem-state");
    let run = TempWorkspace::new("mem-run");
    write_proposals(&run, "a", PROPOSALS);
    let ledger = state.path().join("memory").join("ingested.json");
    fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    fs::write(&ledger, "{ truncated").unwrap();
    assert!(hub(&state)
        .ingest_memory(&project(), &facts(run.path()))
        .is_err());
    assert_eq!(fs::read_to_string(&ledger).unwrap(), "{ truncated");
    assert_eq!(
        document_error(state.path()).map(|document| document.file),
        Some("memory/ingested.json".to_string())
    );
}

#[test]
fn issue_numbers_are_normalized() {
    assert_eq!(normalize_issue("214"), "GH-214");
    assert_eq!(normalize_issue("#214"), "GH-214");
    assert_eq!(normalize_issue("GH-214"), "GH-214");
}

fn mini_project() -> TempWorkspace {
    let project = TempWorkspace::new("mem-proj");
    let docs = project.path().join("Docs");
    fs::create_dir_all(&docs).unwrap();
    fs::write(
        docs.join("guide.md"),
        "# Guide\n\nThe dash needs a cooldown.\n",
    )
    .unwrap();
    project
}

fn wait_reindexed(events: &std::sync::mpsc::Receiver<Value>) -> Value {
    loop {
        let event = events
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("rag.reindexed");
        if event["type"] == EVENT_RAG_REINDEXED {
            return event["data"].clone();
        }
    }
}

#[test]
fn reindex_runs_in_the_background_and_publishes_counters() {
    let state = TempWorkspace::new("mem-state");
    let project = mini_project();
    let hub = hub(&state);
    let events = hub.bus.subscribe();
    let job = ReindexJob::files(
        ProjectRef {
            key: "demo".to_string(),
            root: project.path().to_path_buf(),
        },
        vec![Source::Doc],
        false,
        ReindexTrigger::Api,
    );
    assert_eq!(hub.enqueue_reindex(job), Enqueued::Started);
    let data = wait_reindexed(&events);
    assert_eq!(data["ok"], true);
    assert_eq!(data["indexed"], 1);
    assert!(data["chunks"].as_u64().unwrap() >= 1);
}

#[test]
fn a_merge_reindexes_the_registered_project() {
    let state = TempWorkspace::new("mem-state");
    let project = mini_project();
    let projects = Projects::load(state.path());
    projects.add(project.path().to_str().unwrap());
    let hub = hub(&state);
    let events = hub.bus.subscribe();
    let repo = aidp_core::vault::repo_segment(project.path());
    hub.on_merged("someone-else", &projects);
    assert!(!hub.reindexing());
    hub.on_merged(&repo, &projects);
    let data = wait_reindexed(&events);
    assert_eq!(data["trigger"], "merge");
    assert_eq!(data["indexed"], 1);
}

const KNOWLEDGE_PROPOSALS: &str = r#"{ "proposals": [
  { "action": "add", "domain": "unity", "scope": "project", "slug": "fixed-update-physics",
    "title": "Physique en FixedUpdate", "body": "Les forces du rigidbody sappliquent dans FixedUpdate.",
    "tags": ["physics"], "evidence": "review du run" } ] }"#;

fn vault_hub(state: &TempWorkspace, vault: &TempWorkspace, embedded: bool) -> Arc<MemoryHub> {
    let embedder: Option<Arc<dyn Embedder>> =
        embedded.then(|| Arc::new(FakeEmbedder { dim: 4 }) as _);
    MemoryHub::with_embedder(state.path(), vault.path(), Arc::new(Bus::new()), embedder)
}

fn write_knowledge(run: &TempWorkspace, stage: &str, content: &str) {
    let dir = run.path().join(stage);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(KNOWLEDGE_PROPOSALS_FILE), content).unwrap();
}

fn project_in(workspace: &TempWorkspace) -> ProjectRef {
    ProjectRef {
        key: "demo".to_string(),
        root: workspace.path().to_path_buf(),
    }
}

fn note_path(vault: &TempWorkspace, project: &ProjectRef) -> PathBuf {
    vault
        .path()
        .join("Knowledge")
        .join(&project.key)
        .join("notes/unity/fixed-update-physics.md")
}

#[test]
fn knowledge_proposals_are_ingested_once_with_the_run_as_source() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let workspace = mini_project();
    let run = TempWorkspace::new("mem-run");
    write_knowledge(&run, "05-learn", KNOWLEDGE_PROPOSALS);
    let hub = vault_hub(&state, &vault, false);
    let events = hub.bus.subscribe();
    let project = project_in(&workspace);

    let first = hub.ingest_knowledge(&project, &facts(run.path())).unwrap();
    assert_eq!((first.files, first.added), (1, 1));
    let note = fs::read_to_string(note_path(&vault, &project)).unwrap();
    assert!(note.contains("source: run:run-1\n"), "{note}");
    assert!(note.contains("tags: [physics]\n"));
    let again = hub.ingest_knowledge(&project, &facts(run.path())).unwrap();
    assert_eq!(again.files, 0);
    let event = events
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert_eq!(event["type"], EVENT_KNOWLEDGE_CHANGED);
    assert_eq!(event["data"]["added"], 1);
}

#[test]
fn ingest_run_handles_memory_and_knowledge_files_together() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let workspace = mini_project();
    let run = TempWorkspace::new("mem-run");
    write_proposals(&run, "03-review", PROPOSALS);
    write_knowledge(&run, "05-learn", KNOWLEDGE_PROPOSALS);
    let hub = vault_hub(&state, &vault, false);
    let project = project_in(&workspace);

    let memory = hub.ingest_run(&project, &facts(run.path())).unwrap();
    assert_eq!(memory.files, 1);
    assert!(note_path(&vault, &project).is_file());
}

#[test]
fn a_hub_without_a_vault_leaves_knowledge_proposals_alone() {
    let state = TempWorkspace::new("mem-state");
    let run = TempWorkspace::new("mem-run");
    write_knowledge(&run, "05-learn", KNOWLEDGE_PROPOSALS);
    let report = hub(&state)
        .ingest_knowledge(&project(), &facts(run.path()))
        .unwrap();
    assert_eq!(report.files, 0);
}

#[test]
fn a_refused_knowledge_file_is_reported_and_not_retried() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let workspace = mini_project();
    let run = TempWorkspace::new("mem-run");
    write_knowledge(
        &run,
        "05-learn",
        r#"{ "proposals": [ { "action": "add" } ] }"#,
    );
    let hub = vault_hub(&state, &vault, false);
    let project = project_in(&workspace);
    let first = hub.ingest_knowledge(&project, &facts(run.path())).unwrap();
    assert_eq!((first.files, first.rejected.len()), (0, 1));
    let again = hub.ingest_knowledge(&project, &facts(run.path())).unwrap();
    assert!(again.rejected.is_empty());
    assert!(!vault.path().join("Knowledge").exists());
}

fn wait_trigger(events: &std::sync::mpsc::Receiver<Value>, trigger: &str) -> Value {
    loop {
        let data = wait_reindexed(events);
        if data["trigger"] == trigger {
            return data;
        }
    }
}

fn count(hub: &MemoryHub, sql: &str) -> i64 {
    hub.store()
        .unwrap()
        .read(|connection| Ok(connection.query_row(sql, [], |row| row.get(0))?))
        .unwrap()
}

#[test]
fn a_finished_run_ingests_embeds_memories_and_reindexes_its_sources() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let workspace = mini_project();
    let run = TempWorkspace::new("mem-run");
    write_proposals(&run, "03-review", PROPOSALS);
    write_knowledge(&run, "05-learn", KNOWLEDGE_PROPOSALS);
    let hub = vault_hub(&state, &vault, true);
    let events = hub.bus.subscribe();
    let project = project_in(&workspace);

    hub.finish_run(project, &facts(run.path()));

    let memory_vectors = count(
        &hub,
        "SELECT COUNT(*) FROM chunk_vectors v JOIN chunks c ON c.rowid = v.chunk_id WHERE c.source = 'memory'",
    );
    assert_eq!(
        memory_vectors, 1,
        "memories are embedded without a re-index"
    );
    let data = wait_trigger(&events, "run");
    assert_eq!(data["ok"], true);
    let note_chunks = count(
        &hub,
        "SELECT COUNT(*) FROM chunks WHERE source = 'knowledge'",
    );
    assert!(note_chunks >= 1, "the new note is indexed");
    let note_vectors = count(
        &hub,
        "SELECT COUNT(*) FROM chunk_vectors v JOIN chunks c ON c.rowid = v.chunk_id WHERE c.source = 'knowledge'",
    );
    assert_eq!(note_vectors, note_chunks);
}

fn write_native_run(
    vault: &TempWorkspace,
    repo: &str,
    name: &str,
    ended: Option<String>,
) -> PathBuf {
    let dir = vault
        .path()
        .join("Pipelines")
        .join(repo)
        .join("feature")
        .join(name);
    fs::create_dir_all(&dir).unwrap();
    let view = json!({
        "runId": name, "templateId": "dev", "status": "done",
        "workspace": dir.to_string_lossy(), "runDir": dir.to_string_lossy(),
        "request": { "projectId": "p", "templateId": "dev", "ticket": "GH-7" },
        "startedAt": "2026-01-01T00:00:00+00:00", "endedAt": ended,
        "plan": [], "stages": []
    });
    let state = json!({
        "run_id": name, "pipeline_id": "dev", "pipeline_path": "p.yaml",
        "workspace_root": dir.to_string_lossy(), "run_dir": dir.to_string_lossy(),
        "started_at": "2026-01-01T00:00:00+00:00", "repo": repo, "feature": "feature",
        "stages": []
    });
    let state: aidp_core::models::run_state::RunState = serde_json::from_value(state).unwrap();
    let status = if ended.is_some() { "done" } else { "running" };
    aidp_core::run::testing::seed_native(
        vault.path(),
        &state,
        status,
        ended.is_some(),
        &view.to_string(),
    )
    .unwrap();
    dir
}

#[test]
fn catch_up_ingests_recent_ended_runs_and_reindexes_once() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let workspace = mini_project();
    let projects = Projects::load(state.path());
    projects.add(workspace.path().to_str().unwrap());
    let repo = aidp_core::vault::repo_segment(workspace.path());
    let recent = aidp_util::time::iso_millis(Utc::now() - Duration::days(2));
    let stale = aidp_util::time::iso_millis(Utc::now() - Duration::days(40));
    let fresh_dir = write_native_run(&vault, &repo, "run-recent", Some(recent));
    let old_dir = write_native_run(&vault, &repo, "run-old", Some(stale));
    let live_dir = write_native_run(&vault, &repo, "run-live", None);
    for (dir, slug) in [
        (&fresh_dir, "recent-note"),
        (&old_dir, "old-note"),
        (&live_dir, "live-note"),
    ] {
        fs::write(
            dir.join(KNOWLEDGE_PROPOSALS_FILE),
            KNOWLEDGE_PROPOSALS.replace("fixed-update-physics", slug),
        )
        .unwrap();
    }
    let hub = vault_hub(&state, &vault, false);
    let events = hub.bus.subscribe();

    let report = hub.catch_up(&projects);

    assert_eq!(
        (report.projects, report.runs, report.knowledge_files),
        (1, 1, 1)
    );
    let notes = vault
        .path()
        .join("Knowledge")
        .join(&repo)
        .join("notes/unity");
    assert!(notes.join("recent-note.md").is_file());
    assert!(!notes.join("old-note.md").exists());
    assert!(!notes.join("live-note.md").exists());
    let data = wait_trigger(&events, "catch-up");
    assert_eq!(data["ok"], true);
    let second = hub.catch_up(&projects);
    assert_eq!(second.knowledge_files, 0, "the ledger remembers the file");
}

#[test]
fn catch_up_without_a_vault_does_nothing() {
    let state = TempWorkspace::new("mem-state");
    let projects = Projects::load(state.path());
    let report = hub(&state).catch_up(&projects);
    assert_eq!(report, MemoryCatchUpReport::default());
}

#[test]
fn the_hub_retriever_follows_the_embedder_and_the_lexical_flag() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let workspace = mini_project();
    let hub = vault_hub(&state, &vault, true);
    let store = hub.store().unwrap();
    hub.enqueue_reindex(ReindexJob::files(
        project_in(&workspace),
        vec![Source::Doc],
        false,
        ReindexTrigger::Api,
    ));
    while hub.reindexing() {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let query = aidp_memory::models::search_query::SearchQuery::new("demo", "dash cooldown");
    let hybrid = hub.retriever(&store, None, false).search(&query).unwrap();
    let lexical = hub.retriever(&store, None, true).search(&query).unwrap();
    assert!(
        hybrid.iter().any(|hit| hit.via == Via::Hybrid),
        "{hybrid:?}"
    );
    assert!(lexical.iter().all(|hit| hit.via == Via::Bm25));
}

#[test]
fn concurrent_ingestions_of_one_run_ingest_it_once() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let workspace = mini_project();
    let run = TempWorkspace::new("mem-run");
    write_knowledge(&run, "05-learn", KNOWLEDGE_PROPOSALS);
    let hub = vault_hub(&state, &vault, false);
    let project = project_in(&workspace);
    let run_facts = facts(run.path());
    let files: usize = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| hub.ingest_knowledge(&project, &run_facts).unwrap().files))
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().unwrap())
            .sum()
    });
    assert_eq!(files, 1);
}

#[test]
fn an_issue_key_that_climbs_out_or_names_another_service_has_no_route() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let hub = vault_hub(&state, &vault, false);
    let mut routed = aidp_tickets::testing::sample_ticket("ok", "repo");
    routed.route = Some("code".to_string());
    aidp_tickets::testing::seed_ticket(vault.path(), &routed, "body\n");
    let mut secret = aidp_tickets::testing::sample_ticket("secret", "elsewhere");
    secret.route = Some("art".to_string());
    aidp_tickets::testing::seed_ticket(vault.path(), &secret, "body\n");
    assert!(hub.ticket_route("repo", "ok").is_some());
    assert!(hub.ticket_route("repo", "../secret").is_none());
    assert!(hub.ticket_route("repo", "secret").is_none());
}

fn queued_job(trigger: ReindexTrigger, full: bool) -> ReindexJob {
    ReindexJob::files(project(), vec![Source::Doc], full, trigger)
}

#[test]
fn a_job_for_the_same_work_is_not_queued_twice_and_a_full_one_upgrades_it() {
    let state = TempWorkspace::new("mem-state");
    let hub = hub(&state);
    lock(&hub.queue).running = true;

    assert_eq!(
        hub.enqueue_reindex(queued_job(ReindexTrigger::Api, false)),
        Enqueued::Queued
    );
    assert_eq!(
        hub.enqueue_reindex(queued_job(ReindexTrigger::Api, false)),
        Enqueued::Duplicate
    );
    assert_eq!(
        hub.enqueue_reindex(queued_job(ReindexTrigger::Merge, false)),
        Enqueued::Duplicate
    );
    assert_eq!(
        hub.enqueue_reindex(queued_job(ReindexTrigger::Api, true)),
        Enqueued::Duplicate
    );
    let mut other_sources = queued_job(ReindexTrigger::Api, false);
    other_sources.kind = ReindexKind::Files {
        sources: vec![Source::Code],
        full: false,
    };
    assert_eq!(hub.enqueue_reindex(other_sources), Enqueued::Queued);

    let queue = lock(&hub.queue);
    assert_eq!(queue.jobs.len(), 2);
    assert!(matches!(
        queue.jobs[0].kind,
        ReindexKind::Files { full: true, .. }
    ));
    assert_eq!(queue.jobs[0].trigger.as_str(), "api");
}

#[test]
fn a_flood_of_identical_requests_leaves_one_pending_job() {
    let state = TempWorkspace::new("mem-state");
    let hub = hub(&state);
    lock(&hub.queue).running = true;
    for index in 0..500 {
        hub.enqueue_reindex(queued_job(
            if index % 2 == 0 {
                ReindexTrigger::Api
            } else {
                ReindexTrigger::Merge
            },
            false,
        ));
    }
    assert_eq!(lock(&hub.queue).jobs.len(), 1);
}

fn save_ticket(vault: &TempWorkspace, key: &str, body: &str) {
    let store = aidp_tickets::store::TicketStore::open(vault.path()).unwrap();
    let mut ticket: aidp_tickets::model::Ticket = serde_json::from_value(json!({
        "key": key, "source": "local", "type": "Task", "summary": "Dash esquive", "status": "todo",
        "priority": "Medium", "priority_rank": 3, "service": "demo",
        "created": "2026-11-10T09:36:33Z", "updated": "2026-11-10T09:36:33Z"
    }))
    .unwrap();
    store
        .save(&mut ticket, body, &serde_yaml::Mapping::new())
        .unwrap();
}

fn ticket_hits(hub: &Arc<MemoryHub>, words: &str) -> Vec<String> {
    let store = hub.store().unwrap();
    let mut query = aidp_memory::models::search_query::SearchQuery::new("demo", words);
    query.sources = vec![Source::Ticket];
    aidp_memory::retriever::Bm25Retriever::new(&store, None)
        .search(&query)
        .unwrap()
        .into_iter()
        .map(|hit| hit.path)
        .collect()
}

#[test]
fn a_ticket_text_reaches_the_index_after_the_next_tick_and_a_change_replaces_it() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let _isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    let hub = vault_hub(&state, &vault, true);
    let events = hub.bus.subscribe();
    save_ticket(&vault, "LOC-1", "Le dash traverse les ennemis.");

    hub.on_tick();
    let data = wait_reindexed(&events);
    assert_eq!(data["ok"], true);
    assert_eq!(data["trigger"], "ticket-text");
    assert_eq!(ticket_hits(&hub, "traverse"), ["tickets/LOC-1.md"]);
    let database = aidp_state::vault_binding::resolve_for_vault(vault.path())
        .unwrap()
        .0;
    assert!(!ticket_text_feed::has_pending(&database));

    hub.on_tick();
    assert!(!hub.reindexing(), "nothing pending, nothing queued");

    save_ticket(&vault, "LOC-1", "Le dash est supprime.");
    hub.on_tick();
    wait_reindexed(&events);
    assert!(ticket_hits(&hub, "traverse").is_empty());
    assert_eq!(ticket_hits(&hub, "supprime"), ["tickets/LOC-1.md"]);
}

#[test]
fn without_the_model_nothing_is_queued_and_the_texts_keep_waiting() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let _isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    let hub = vault_hub(&state, &vault, false);
    save_ticket(&vault, "LOC-1", "Le dash traverse les ennemis.");

    hub.on_tick();

    assert!(!hub.reindexing());
    assert!(!state.path().join("memory").join("memory.db").exists());
    let database = aidp_state::vault_binding::resolve_for_vault(vault.path())
        .unwrap()
        .0;
    assert!(ticket_text_feed::has_pending(&database));
}

#[test]
fn the_first_start_queues_every_existing_ticket_text_once() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let _isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    let hub = vault_hub(&state, &vault, false);
    save_ticket(&vault, "LOC-1", "Texte un.");
    save_ticket(&vault, "LOC-2", "Texte deux.");
    let database = aidp_state::vault_binding::resolve_for_vault(vault.path())
        .unwrap()
        .0;
    let pending = ticket_text_feed::read_batch(&database, 10).unwrap();
    ticket_text_feed::clear(&database, &pending).unwrap();

    hub.seed_ticket_text();
    assert_eq!(
        ticket_text_feed::read_batch(&database, 10).unwrap().len(),
        2
    );
    let pending = ticket_text_feed::read_batch(&database, 10).unwrap();
    ticket_text_feed::clear(&database, &pending).unwrap();
    hub.seed_ticket_text();
    assert!(!ticket_text_feed::has_pending(&database));
}

#[test]
fn an_unreadable_ticket_text_queue_is_not_reported_as_an_embedding_failure() {
    let state = TempWorkspace::new("mem-state");
    let vault = TempWorkspace::new("mem-vault");
    let _isolated = aidp_state::vault_binding::IsolatedState::bind(vault.path()).unwrap();
    let hub = vault_hub(&state, &vault, true);
    let events = hub.bus.subscribe();
    let database = aidp_state::vault_binding::resolve_for_vault(vault.path())
        .unwrap()
        .0;
    database
        .write(|transaction| {
            transaction.execute("DROP TABLE ticket_text_dirty", [])?;
            Ok(())
        })
        .unwrap();

    hub.enqueue_ticket_text();

    let data = wait_reindexed(&events);
    assert_eq!(data["ok"], false);
    assert!(data.to_string().contains("ticket text feed: "), "{data}");
    assert!(!data.to_string().contains("embedding model"), "{data}");
}

const GONE_WORKTREE: &str = "GH-282_bug_capped_stop_0_1";
const STANDALONE_REPO: &str = "standalone";

#[test]
fn a_workspace_that_is_no_repository_gives_no_project_and_a_repository_keys_by_its_folder() {
    let state = TempWorkspace::new("mem-workspace");
    let projects = Projects::load(state.path());
    let gone = state.path().join(GONE_WORKTREE);
    fs::create_dir_all(&gone).unwrap();
    let repository = state.path().join(STANDALONE_REPO);
    fs::create_dir_all(repository.join(GIT_DIR)).unwrap();

    assert!(project_for_workspace(&projects, &gone).is_none());
    assert_eq!(
        project_for_workspace(&projects, &repository).map(|project| project.key),
        Some(STANDALONE_REPO.to_string())
    );
}

#[test]
fn a_purged_run_still_gives_its_issue_and_pull_request() {
    let view = json!({
        "runId": "r1", "templateId": "dev", "status": "done", "workspace": ".", "runDir": ".",
        "startedAt": "2026-01-01T00:00:00Z", "stages": [],
        "request": {"projectId": "p", "templateId": "dev", "ticket": "AB-9", "inputs": {"pr": "https://x/y/pull/7", "prompt": "long"}},
    });
    let purged: NativeRunView = serde_json::from_str(
        &aidp_core::run::testing::purged_view_json(&view.to_string()).unwrap(),
    )
    .unwrap();
    let facts = facts_of(&purged);
    assert_eq!(
        facts.issue,
        facts_of(&serde_json::from_value(view).unwrap()).issue
    );
    assert!(facts.issue.is_some());
    assert_eq!(facts.pr, Some(7));
}

#[test]
fn memory_notes_are_exported_under_the_project_key_not_the_repo_name() {
    let state = TempWorkspace::new("mem-notes");
    let vault = TempWorkspace::new("mem-notes");
    let workspace = TempWorkspace::new("mem-notes");
    let project = project_in(&workspace);
    let hub = vault_hub(&state, &vault, false);
    let mut new = aidp_memory::models::new_memory::NewMemory::proposal(
        "demo",
        aidp_memory::models::enums::memory_kind::MemoryKind::Lesson,
        "Une regle",
        "Un texte.",
    );
    new.status = aidp_memory::models::enums::memory_status::MemoryStatus::Active;
    MemoryManager::new(&hub.store().unwrap()).add(new).unwrap();
    hub.sync_notes(&project);
    assert!(vault.path().join("Knowledge/demo/_memories").is_dir());
}

#[test]
fn a_run_target_names_an_issue_only_as_a_ticket_key_other_than_its_pull_request() {
    let issue = |target: &str| {
        let view: NativeRunView = serde_json::from_value(json!({
            "runId": "r1", "templateId": "dev", "status": "done", "workspace": ".", "runDir": ".",
            "startedAt": "2026-01-01T00:00:00Z", "stages": [],
            "request": {"projectId": "p", "templateId": "dev", "target": target, "inputs": {"pr": "214"}},
        }))
        .unwrap();
        facts_of(&view).issue
    };
    assert_eq!(issue("214"), None);
    assert_eq!(issue("GH-214"), None);
    assert_eq!(issue("fix the dash"), None);
    assert_eq!(issue("AB-9").as_deref(), Some("AB-9"));
}

#[test]
fn a_slow_handling_never_drops_an_event_of_the_bus() {
    let state = TempWorkspace::new("mem-state");
    let hub = hub(&state);
    let (release, blocked) = std::sync::mpsc::channel::<()>();
    let (seen, handled) = std::sync::mpsc::channel();
    spawn_relay(hub.bus.subscribe(), move |event| {
        let _ = blocked.recv();
        let _ = seen.send(event);
    })
    .unwrap();

    let total = aidp_gateway_base::bus::SUBSCRIBER_CAPACITY + 200;
    for index in 0..total {
        hub.bus.emit(EVENT_FLOW_MERGED, json!({}));
        if index % 100 == 0 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    drop(release);

    for _ in 0..total {
        handled
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
    }
}

#[test]
fn the_outcome_of_a_re_index_keeps_its_published_fields() {
    let job = queued_job(ReindexTrigger::CatchUp, false);
    let report = IndexReport {
        indexed: 1,
        updated: 2,
        removed: 3,
        unchanged: 4,
        chunks: 5,
        embedded: 6,
        duration_ms: 7,
        ..Default::default()
    };
    assert_eq!(
        reindex_payload(&job, &report).to_string(),
        r#"{"chunks":5,"durationMs":7,"embedded":6,"indexed":1,"ok":true,"project":"demo","removed":3,"trigger":"catch-up","unchanged":4,"updated":2}"#
    );
    assert_eq!(
        failure_payload(&job, "boom").to_string(),
        r#"{"error":"boom","ok":false,"project":"demo","trigger":"catch-up"}"#
    );
}
