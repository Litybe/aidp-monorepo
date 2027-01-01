use super::*;
use crate::budget::BudgetStats;
use crate::budget_ticket::TicketCeilings;
use crate::ledger;
use crate::model::Status;
use crate::models::list_filter::ListFilter;
use crate::store::TicketStore;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_testkit::write_file::write_file;
use std::collections::BTreeMap;

const SERVICE: &str = "PixelHood";
const LIVE_FILES: [(&str, &str); 4] = [
    (
        "GH-401.md",
        include_str!("../fixtures/legacy_todo/live_done.md"),
    ),
    (
        "GH-378.md",
        include_str!("../fixtures/legacy_todo/live_a.md"),
    ),
    (
        "GH-389.md",
        include_str!("../fixtures/legacy_todo/live_b.md"),
    ),
    (
        "LOC-7.md",
        include_str!("../fixtures/legacy_todo/live_working.md"),
    ),
];
const ARCHIVED_NOTE: &str = include_str!("../fixtures/legacy_todo/archived.md");
const UNROUTED_NOTE: &str = include_str!("../fixtures/legacy_todo/unrouted.md");
const BROKEN_NOTE: &str = include_str!("../fixtures/legacy_todo/broken.md");
const BOARD_NOTE: &str = include_str!("../fixtures/legacy_todo/board.md");
const EVENTS: &str = include_str!("../fixtures/legacy_todo/events.jsonl");
const DAMAGED_EVENTS: &str = include_str!("../fixtures/legacy_todo/events_damaged.jsonl");
const REAL_EVENTS: &str = include_str!("../fixtures/legacy_todo/real-events.jsonl");
const COUNTER: &str = include_str!("../fixtures/legacy_todo/counter.json");
const BUDGET_STATS: &str = include_str!("../fixtures/legacy_todo/budget-stats.json");
const TICKET_BUDGET: &str = include_str!("../fixtures/legacy_todo/ticket-budget.json");
const GITHUB_SYNC: &str = include_str!("../fixtures/legacy_todo/github-sync.json");
const CONFIG: &str = include_str!("../fixtures/legacy_todo/config.yaml");
const ROUTING: &str = include_str!("../fixtures/legacy_todo/routing.yaml");
const GOOD_EVENTS: usize = 13;

fn legacy_tree(vault: &Path) -> PathBuf {
    let todo = vault.join(LEGACY_TODO_DIR);
    for (name, text) in LIVE_FILES {
        write_file(&todo.join(SERVICE), name, text);
    }
    write_file(
        &todo.join(SERVICE).join("archive"),
        "LOC-3.md",
        ARCHIVED_NOTE,
    );
    write_file(&todo.join("unrouted"), "GH-900.md", UNROUTED_NOTE);
    write_file(&todo.join(SERVICE), "broken.md", BROKEN_NOTE);
    write_file(&todo.join(SERVICE), "_PixelHood.md", BOARD_NOTE);
    write_file(&todo, "_TODO.md", BOARD_NOTE);
    let state = todo.join(LEGACY_STATE_DIR);
    write_file(&state, LEGACY_EVENTS_FILE, EVENTS);
    write_file(&state, LEGACY_COUNTER_FILE, COUNTER);
    write_file(&state, LEGACY_BUDGET_STATS_FILE, BUDGET_STATS);
    write_file(&state, LEGACY_TICKET_BUDGET_FILE, TICKET_BUDGET);
    write_file(&state, LEGACY_GITHUB_SYNC_FILE, GITHUB_SYNC);
    write_file(&todo, CONFIG_YAML_FILE, CONFIG);
    write_file(&todo, ROUTING_FILE, ROUTING);
    todo
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.insert(path.clone(), fs::read(&path).unwrap());
            }
        }
    }
    files
}

#[test]
fn a_realistic_tree_is_imported_once_without_touching_the_old_files() {
    let workspace = TempWorkspace::new("import-tree");
    let todo = legacy_tree(workspace.path());
    let before = snapshot(&todo);

    let store = TicketStore::open(workspace.path()).unwrap();

    assert_eq!(snapshot(&todo), before);
    let live = store.list(&ListFilter::default()).unwrap();
    let mut live_keys: Vec<_> = live.iter().map(|ticket| ticket.key.as_str()).collect();
    live_keys.sort_unstable();
    assert_eq!(live_keys, ["GH-378", "GH-389", "GH-401", "GH-900", "LOC-7"]);
    let everything = store
        .list(&ListFilter {
            archived: true,
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(everything.len(), 6);
    assert!(!live.iter().any(|ticket| ticket.key == "LOC-3"));
    assert_eq!(store.get("LOC-3").unwrap().0.status, Status::Done);
    assert_eq!(store.get("GH-900").unwrap().0.service, "unrouted");
}

#[test]
fn text_status_autopilot_and_unknown_keys_round_trip_exactly() {
    let workspace = TempWorkspace::new("import-roundtrip");
    legacy_tree(workspace.path());
    let store = TicketStore::open(workspace.path()).unwrap();

    for (name, text) in LIVE_FILES
        .iter()
        .copied()
        .chain([("LOC-3.md", ARCHIVED_NOTE), ("GH-900.md", UNROUTED_NOTE)])
    {
        let parsed = note::parse(text).unwrap();
        let (ticket, body, extra) = store.get(name.trim_end_matches(".md")).unwrap();
        assert_eq!(ticket, parsed.ticket, "{name}");
        assert_eq!(body, parsed.body, "{name}");
        assert_eq!(extra, parsed.extra, "{name}");
        assert_eq!(
            note::render(&ticket, &body, &extra),
            note::render(&parsed.ticket, &parsed.body, &parsed.extra),
            "{name}"
        );
    }
    let (working, body, extra) = store.get("LOC-7").unwrap();
    assert_eq!(working.status, Status::InProgress);
    assert_eq!(working.autopilot.session_id.as_deref(), Some("sess-42"));
    assert_eq!(
        working.autopilot.pr.as_ref().and_then(|pr| pr.number),
        Some(55)
    );
    assert_eq!(working.autopilot.manual_priority, Some(true));
    assert!(body.contains("## Notes locales\n\n- ne pas oublier la torche\n"));
    assert!(body.contains("```yaml\n---\nnot: frontmatter\n```"));
    assert_eq!(
        extra.get("reviewer").and_then(|value| value.as_str()),
        Some("alice")
    );
    assert!(extra.contains_key("x_custom"));
}

#[test]
fn journal_counter_documents_and_config_come_along() {
    let workspace = TempWorkspace::new("import-state");
    legacy_tree(workspace.path());

    let store = TicketStore::open(workspace.path()).unwrap();

    assert_eq!(ledger::read(workspace.path(), None, 100).len(), GOOD_EVENTS);
    let own = ledger::read(workspace.path(), Some("LOC-7"), 10);
    assert_eq!(own.len(), 1);
    assert_eq!(own[0].session_id.as_deref(), Some("sess-42"));
    assert_eq!(store.allocate_key().unwrap(), "LOC-8");
    assert!(BudgetStats::load(workspace.path()) != BudgetStats::default());
    assert_eq!(
        TicketCeilings::load(workspace.path()).tokens.get("GH-261"),
        Some(&1_500_000)
    );
    let sync: serde_json::Value =
        crate::state_access::load_document(workspace.path(), META_GITHUB_SYNC)
            .unwrap()
            .unwrap();
    assert_eq!(sync["source"], "github");
    let dir = store.config_dir().unwrap();
    assert_eq!(
        fs::read_to_string(dir.join(CONFIG_YAML_FILE)).unwrap(),
        CONFIG
    );
    assert_eq!(fs::read_to_string(dir.join(ROUTING_FILE)).unwrap(), ROUTING);
    assert!(store.config().dispatcher.paused);
}

#[test]
fn the_report_counts_what_was_imported_and_what_failed() {
    let workspace = TempWorkspace::new("import-report");
    let todo = legacy_tree(workspace.path());
    let store = TicketStore::open(workspace.path()).unwrap();

    let text = store
        .database()
        .read(|connection| Ok(aidp_state::meta::meta_get(connection, META_IMPORT_REPORT)?))
        .unwrap()
        .unwrap();
    let report: serde_json::Value = serde_json::from_str(&text).unwrap();

    assert_eq!(report["found"], true);
    assert_eq!(report["tickets"], 5);
    assert_eq!(report["archived"], 1);
    assert_eq!(report["events"], GOOD_EVENTS);
    assert_eq!(report["bad_events"], 1);
    let failures = report["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        failures[0]["path"].as_str().unwrap(),
        todo.join(SERVICE).join("broken.md").display().to_string()
    );
}

#[test]
fn a_second_open_never_imports_again() {
    let workspace = TempWorkspace::new("import-idempotent");
    let todo = legacy_tree(workspace.path());
    let store = TicketStore::open(workspace.path()).unwrap();
    store.move_to_service("LOC-7", "other").unwrap();
    write_file(
        &todo.join(SERVICE),
        "GH-5000.md",
        LIVE_FILES[0].1.replace("GH-401", "GH-5000"),
    );
    store
        .database()
        .write(|tx| Ok(tx.execute("DELETE FROM ticket_events", [])?))
        .unwrap();

    let again = TicketStore::open(workspace.path()).unwrap();

    assert_eq!(again.get("LOC-7").unwrap().0.service, "other");
    assert!(!again.contains("GH-5000"));
    assert!(ledger::read(workspace.path(), None, 100).is_empty());
}

#[test]
fn a_vault_without_a_ticket_folder_imports_nothing_and_creates_none() {
    let workspace = TempWorkspace::new("import-none");

    let store = TicketStore::open(workspace.path()).unwrap();

    assert!(store.list(&ListFilter::default()).unwrap().is_empty());
    assert!(!workspace.path().join(LEGACY_TODO_DIR).exists());
    assert_eq!(store.allocate_key().unwrap(), "LOC-1");
}

#[test]
fn an_existing_config_in_the_state_directory_is_not_overwritten() {
    let workspace = TempWorkspace::new("import-keep-config");
    legacy_tree(workspace.path());
    let config_path = aidp_state::vault_binding::resolve_for_vault(workspace.path())
        .unwrap()
        .0;
    let dir = config_path
        .file_path()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    write_file(&dir, CONFIG_YAML_FILE, "local:\n  key_prefix: ZED\n");

    let store = TicketStore::open(workspace.path()).unwrap();

    assert_eq!(store.config().local.key_prefix, "ZED");
    assert_eq!(fs::read_to_string(dir.join(ROUTING_FILE)).unwrap(), ROUTING);
}

fn journal_events(vault: &Path) -> usize {
    ledger::read(vault, None, 100_000).len()
}

fn stored_report(store: &TicketStore) -> serde_json::Value {
    let text = store
        .database()
        .read(|connection| Ok(aidp_state::meta::meta_get(connection, META_IMPORT_REPORT)?))
        .unwrap()
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn vault_with_journal(name: &str, journal: &str) -> TempWorkspace {
    let workspace = TempWorkspace::new(name);
    let todo = workspace.path().join(LEGACY_TODO_DIR);
    write_file(&todo.join(SERVICE), LIVE_FILES[0].0, LIVE_FILES[0].1);
    write_file(&todo.join(LEGACY_STATE_DIR), LEGACY_EVENTS_FILE, journal);
    workspace
}

#[test]
fn a_line_is_decoded_as_a_stream_of_events() {
    let one = r#"{"ts":"2026-11-10T13:42:08Z","key":"GH-1","to":"done","actor":"flow"}"#;
    let two = one.replace("GH-1", "GH-2");

    let both = parse_line(&format!("{one}{two}"));
    assert_eq!(both.events.len(), 2);
    assert_eq!(both.rest, None);

    let truncated = parse_line(&format!("{one}{}", &two[..20]));
    assert_eq!(truncated.events.len(), 1);
    assert_eq!(truncated.rest.as_deref(), Some(&two[..20]));

    let garbage = parse_line("not json at all");
    assert!(garbage.events.is_empty());
    assert_eq!(garbage.rest.as_deref(), Some("not json at all"));

    let trailing = parse_line(&format!("{one} not json"));
    assert_eq!(trailing.events.len(), 1);
    assert_eq!(trailing.rest.as_deref(), Some("not json"));
}

#[test]
fn concatenated_truncated_and_garbage_lines_lose_no_complete_event() {
    let workspace = vault_with_journal("import-damaged", DAMAGED_EVENTS);
    let store = TicketStore::open(workspace.path()).unwrap();

    assert_eq!(journal_events(workspace.path()), 4);
    let report = stored_report(&store);
    assert_eq!(report["events"], 4);
    assert_eq!(report["recovered_events"], 3);
    assert_eq!(report["bad_events"], 2);
    let fragments = report["bad_fragments"].as_array().unwrap();
    assert_eq!(fragments[0]["line"], 2);
    assert_eq!(
        fragments[0]["text"],
        r#"{"ts":"2026-11-10T18:21:10.101062700Z","key":"GH-3"#
    );
    assert_eq!(fragments[1]["line"], 5);
    assert_eq!(
        fragments[1]["text"],
        r#"garbage {"ts":"2026-11-11T08:00:00Z"}"#
    );
}

#[test]
fn the_real_sample_journal_imports_every_json_object_it_holds() {
    let present: usize = REAL_EVENTS
        .lines()
        .map(|line| {
            serde_json::Deserializer::from_str(line)
                .into_iter::<serde_json::Value>()
                .filter(Result::is_ok)
                .count()
        })
        .sum();
    let workspace = vault_with_journal("import-real-journal", REAL_EVENTS);
    let store = TicketStore::open(workspace.path()).unwrap();

    assert_eq!(present, 705);
    assert_eq!(journal_events(workspace.path()), present);
    let report = stored_report(&store);
    assert_eq!(report["events"], present);
    assert_eq!(report["recovered_events"], 5);
    assert_eq!(report["bad_events"], 0);
    assert!(report["bad_fragments"].as_array().unwrap().is_empty());
}

#[test]
fn the_repair_adds_only_the_missing_events_once() {
    let workspace = vault_with_journal("import-repair", DAMAGED_EVENTS);
    let store = TicketStore::open(workspace.path()).unwrap();
    store
        .database()
        .write(|transaction| {
            transaction.execute(
                "DELETE FROM ticket_events WHERE ticket_key IN ('GH-385', 'GH-343')",
                [],
            )?;
            transaction.execute("DELETE FROM meta WHERE key = ?1", [META_JOURNAL_REPAIRED])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(journal_events(workspace.path()), 2);

    for _ in 0..2 {
        store
            .database()
            .write(|transaction| repair_journal(transaction, workspace.path()))
            .unwrap();
        assert_eq!(journal_events(workspace.path()), 4);
    }

    let report = stored_report(&store);
    assert_eq!(report["repaired_events"], 0);
    assert_eq!(report["events"], 6);
    assert_eq!(report["bad_events"], 2);
    let marker = store
        .database()
        .read(|connection| {
            Ok(aidp_state::meta::meta_get(
                connection,
                META_JOURNAL_REPAIRED,
            )?)
        })
        .unwrap();
    assert!(marker.is_some());
}

#[test]
fn an_unreadable_journal_leaves_the_import_to_be_run_again() {
    let workspace = TempWorkspace::new("import-unreadable");
    let todo = legacy_tree(workspace.path());
    let journal = todo.join(LEGACY_STATE_DIR).join(LEGACY_EVENTS_FILE);
    fs::remove_file(&journal).unwrap();
    fs::create_dir(&journal).unwrap();

    let store = TicketStore::open(workspace.path()).unwrap();
    let report = stored_report(&store);
    assert_eq!(report["failures"].as_array().unwrap().len(), 2);
    drop(store);

    fs::remove_dir(&journal).unwrap();
    write_file(&todo.join(LEGACY_STATE_DIR), LEGACY_EVENTS_FILE, EVENTS);
    let database =
        std::sync::Arc::new(aidp_state::db::StateDb::open_in(workspace.state_dir()).unwrap());
    let store = TicketStore::open_with(workspace.path(), database).unwrap();

    assert_eq!(stored_report(&store)["events"], GOOD_EVENTS);
    assert_eq!(journal_events(workspace.path()), GOOD_EVENTS);
}

#[test]
fn a_stored_report_reads_back_as_it_was_written() {
    let stored = concat!(
        r#"{"found":true,"tickets":5,"archived":1,"duplicates":0,"events":4,"bad_events":1,"#,
        r#""recovered_events":3,"repaired_events":2,"bad_fragments":[{"line":7,"text":"x"}],"#,
        r#""files":["a.md"],"failures":[{"path":"b.md","error":"e"}]}"#
    );
    let report: ImportReport = serde_json::from_str(stored).unwrap();
    assert_eq!(serde_json::to_string(&report).unwrap(), stored);
}
