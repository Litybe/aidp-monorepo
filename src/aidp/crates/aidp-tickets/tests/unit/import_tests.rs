use super::*;
use crate::budget::BudgetStats;
use crate::budget_ticket::TicketCeilings;
use crate::model::Status;
use crate::store::{ListFilter, TicketStore};
use aidp_testkit::TempWorkspace;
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
const COUNTER: &str = include_str!("../fixtures/legacy_todo/counter.json");
const BUDGET_STATS: &str = include_str!("../fixtures/legacy_todo/budget-stats.json");
const TICKET_BUDGET: &str = include_str!("../fixtures/legacy_todo/ticket-budget.json");
const GITHUB_SYNC: &str = include_str!("../fixtures/legacy_todo/github-sync.json");
const CONFIG: &str = include_str!("../fixtures/legacy_todo/config.yaml");
const ROUTING: &str = include_str!("../fixtures/legacy_todo/routing.yaml");
const GOOD_EVENTS: usize = 13;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn legacy_tree(vault: &Path) -> PathBuf {
    let todo = vault.join(LEGACY_TODO_DIR);
    for (name, text) in LIVE_FILES {
        write(&todo.join(SERVICE).join(name), text);
    }
    write(
        &todo.join(SERVICE).join("archive").join("LOC-3.md"),
        ARCHIVED_NOTE,
    );
    write(&todo.join("unrouted").join("GH-900.md"), UNROUTED_NOTE);
    write(&todo.join(SERVICE).join("broken.md"), BROKEN_NOTE);
    write(&todo.join(SERVICE).join("_PixelHood.md"), BOARD_NOTE);
    write(&todo.join("_TODO.md"), BOARD_NOTE);
    let state = todo.join(LEGACY_STATE_DIR);
    write(&state.join(LEGACY_EVENTS_FILE), EVENTS);
    write(&state.join(LEGACY_COUNTER_FILE), COUNTER);
    write(&state.join(LEGACY_BUDGET_STATS_FILE), BUDGET_STATS);
    write(&state.join(LEGACY_TICKET_BUDGET_FILE), TICKET_BUDGET);
    write(&state.join(LEGACY_GITHUB_SYNC_FILE), GITHUB_SYNC);
    write(&todo.join(CONFIG_FILE), CONFIG);
    write(&todo.join(ROUTING_FILE), ROUTING);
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
    let live = store.list(&ListFilter::default());
    let mut live_keys: Vec<_> = live.iter().map(|ticket| ticket.key.as_str()).collect();
    live_keys.sort_unstable();
    assert_eq!(live_keys, ["GH-378", "GH-389", "GH-401", "GH-900", "LOC-7"]);
    let everything = store.list(&ListFilter {
        archived: true,
        ..ListFilter::default()
    });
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
        crate::state_access::load_document(workspace.path(), META_GITHUB_SYNC).unwrap();
    assert_eq!(sync["source"], "github");
    let dir = store.config_dir().unwrap();
    assert_eq!(fs::read_to_string(dir.join(CONFIG_FILE)).unwrap(), CONFIG);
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
        .read(|connection| {
            Ok(crate::state_access::meta_get(
                connection,
                META_IMPORT_REPORT,
            )?)
        })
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
    write(
        &todo.join(SERVICE).join("GH-5000.md"),
        &LIVE_FILES[0].1.replace("GH-401", "GH-5000"),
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

    assert!(store.list(&ListFilter::default()).is_empty());
    assert!(!workspace.path().join(LEGACY_TODO_DIR).exists());
    assert_eq!(store.allocate_key().unwrap(), "LOC-1");
}

#[test]
fn an_existing_config_in_the_state_directory_is_not_overwritten() {
    let workspace = TempWorkspace::new("import-keep-config");
    legacy_tree(workspace.path());
    let config_path = aidp_state::resolve_for_vault(workspace.path()).unwrap().0;
    let dir = config_path
        .file_path()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    write(&dir.join(CONFIG_FILE), "local:\n  key_prefix: ZED\n");

    let store = TicketStore::open(workspace.path()).unwrap();

    assert_eq!(store.config().local.key_prefix, "ZED");
    assert_eq!(fs::read_to_string(dir.join(ROUTING_FILE)).unwrap(), ROUTING);
}
