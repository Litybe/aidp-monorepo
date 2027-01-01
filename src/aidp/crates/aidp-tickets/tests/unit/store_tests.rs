use super::*;
use crate::model::Status;
use crate::models::constants::sql::{SELECT_ARCHIVABLE, SELECT_PURGEABLE_TICKETS};
#[path = "test_support.rs"]
#[allow(clippy::duplicate_mod)]
mod test_support;

use aidp_testkit::temp_workspace::TempWorkspace;
use test_support::{seed, seed_exact, ticket as shared_ticket, SEED_BODY};

const SERVICE_A: &str = "svc";
const SERVICE_B: &str = "other";

fn local(key: &str, service: &str) -> Ticket {
    let mut ticket = shared_ticket(key, Source::Local);
    ticket.service = service.to_string();
    ticket
}

fn keys(tickets: &[Ticket]) -> Vec<String> {
    tickets.iter().map(|ticket| ticket.key.clone()).collect()
}

#[test]
fn open_without_any_todo_folder_serves_an_empty_store_and_writes_a_default_config() {
    let workspace = TempWorkspace::new("open-creates");
    let store = TicketStore::open(workspace.path()).unwrap();

    assert!(!workspace.path().join("TODO").exists());
    assert!(store.list(&ListFilter::default()).unwrap().is_empty());
    let config_path = store.config_dir().unwrap().join("config.yaml");
    assert_eq!(
        fs::read_to_string(config_path).unwrap(),
        config::default_yaml()
    );
    assert_eq!(*store.config(), Config::default());
}

#[test]
fn open_does_not_overwrite_an_existing_config() {
    let workspace = TempWorkspace::new("open-preserves");
    let first = TicketStore::open(workspace.path()).unwrap();
    let config_path = first.config_dir().unwrap().join("config.yaml");
    fs::write(&config_path, "local:\n  key_prefix: ZED\n").unwrap();

    let store = TicketStore::open(workspace.path()).unwrap();

    assert_eq!(
        fs::read_to_string(&config_path).unwrap(),
        "local:\n  key_prefix: ZED\n"
    );
    assert_eq!(store.config().local.key_prefix, "ZED");
}

#[test]
fn list_filters_by_status_service_source_and_archive() {
    let workspace = TempWorkspace::new("list-filters");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut queued = local("LOC-2", SERVICE_A);
    queued.status = Status::Queued;
    let mut mirror = shared_ticket("LOC-3", Source::Github);
    mirror.service = SERVICE_B.to_string();
    seed(&store, &local("LOC-1", SERVICE_A));
    seed(&store, &queued);
    seed(&store, &mirror);
    let mut finished = local("LOC-4", SERVICE_A);
    finished.status = Status::Done;
    seed_exact(&store, &finished, true);

    let mut everything = keys(&store.list(&ListFilter::default()).unwrap());
    assert_eq!(everything.remove(0), "LOC-3");
    everything.sort();
    assert_eq!(everything, ["LOC-1", "LOC-2"]);
    let by_status = store
        .list(&ListFilter {
            status: vec![Status::Queued],
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(keys(&by_status), ["LOC-2"]);
    let by_service = store
        .list(&ListFilter {
            service: Some(SERVICE_B.to_string()),
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(keys(&by_service), ["LOC-3"]);
    let by_source = store
        .list(&ListFilter {
            source: Some(Source::Local),
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(by_source.len(), 2);
    let with_archive = store
        .list(&ListFilter {
            archived: true,
            ..ListFilter::default()
        })
        .unwrap();
    assert_eq!(with_archive.len(), 4);
}

#[test]
fn get_returns_the_text_and_unknown_keys_exactly() {
    let workspace = TempWorkspace::new("get-roundtrip");
    let store = TicketStore::open(workspace.path()).unwrap();
    let body = "# Title\n\n```yaml\n---\nnot: frontmatter\n```\n\n## Notes locales\n- keep me\n";
    let mut extra = serde_yaml::Mapping::new();
    extra.insert("zeta".into(), "last".into());
    extra.insert("alpha".into(), serde_yaml::from_str("[1, {a: b}]").unwrap());
    let mut ticket = local("LOC-1", SERVICE_A);

    store.save(&mut ticket, body, &extra).unwrap();
    let (back, back_body, back_extra) = store.get("LOC-1").unwrap();

    assert_eq!(back, ticket);
    assert_eq!(back_body, body);
    assert_eq!(back_extra, extra);
    assert!(store.get("LOC-404").is_err());
}

#[test]
fn save_bumps_updated_and_recomputes_derived_fields() {
    let workspace = TempWorkspace::new("save-derived");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut ticket = local("LOC-1", SERVICE_A);
    ticket.updated = chrono::DateTime::UNIX_EPOCH;
    ticket.tags.clear();

    store
        .save(&mut ticket, SEED_BODY, &serde_yaml::Mapping::new())
        .unwrap();

    let (back, _, _) = store.get("LOC-1").unwrap();
    assert!(back.updated > chrono::DateTime::UNIX_EPOCH);
    assert!(back.tags.contains(&"service/svc".to_string()));
}

#[test]
fn saving_a_reopened_archived_ticket_makes_it_live_again() {
    let workspace = TempWorkspace::new("reopen");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut finished = local("LOC-1", SERVICE_A);
    finished.status = Status::Done;
    seed_exact(&store, &finished, true);
    assert!(store.list(&ListFilter::default()).unwrap().is_empty());

    let (mut ticket, body, extra) = store.get("LOC-1").unwrap();
    ticket.status = Status::Todo;
    store.save(&mut ticket, &body, &extra).unwrap();

    assert_eq!(
        keys(&store.list(&ListFilter::default()).unwrap()),
        ["LOC-1"]
    );
}

#[test]
fn allocate_key_is_above_the_counter_and_every_existing_key() {
    let workspace = TempWorkspace::new("allocate");
    let store = TicketStore::open(workspace.path()).unwrap();
    assert_eq!(store.allocate_key().unwrap(), "LOC-1");
    assert_eq!(store.allocate_key().unwrap(), "LOC-2");
    seed(&store, &local("LOC-40", SERVICE_A));
    let mut archived = local("LOC-50", SERVICE_A);
    archived.status = Status::Done;
    seed_exact(&store, &archived, true);

    assert_eq!(store.allocate_key().unwrap(), "LOC-51");
}

#[test]
fn concurrent_allocations_never_collide_even_across_database_handles() {
    let workspace = TempWorkspace::new("allocate-race");
    let vault = workspace.path().to_path_buf();
    let state = tempfile::tempdir().unwrap();
    let handles = [
        Arc::new(StateDb::open_in(state.path()).unwrap()),
        Arc::new(StateDb::open_in(state.path()).unwrap()),
    ];
    let workers: Vec<_> = handles
        .into_iter()
        .map(|database| {
            let vault = vault.clone();
            std::thread::spawn(move || {
                let store = TicketStore::open_with(&vault, database).unwrap();
                (0..40)
                    .map(|_| store.allocate_key().unwrap())
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    let mut all: Vec<String> = workers
        .into_iter()
        .flat_map(|worker| worker.join().unwrap())
        .collect();
    all.sort();
    all.dedup();

    assert_eq!(all.len(), 80);
}

#[test]
fn move_to_service_changes_the_service_and_tags() {
    let workspace = TempWorkspace::new("move");
    let store = TicketStore::open(workspace.path()).unwrap();
    seed(&store, &local("LOC-1", SERVICE_A));

    store.move_to_service("LOC-1", SERVICE_B).unwrap();

    let (moved, body, _) = store.get("LOC-1").unwrap();
    assert_eq!(moved.service, SERVICE_B);
    assert!(moved.tags.contains(&"service/other".to_string()));
    assert_eq!(body, SEED_BODY);
    assert!(store.move_to_service("LOC-1", "../..").is_err());
    assert!(store.move_to_service("LOC-404", SERVICE_B).is_err());
}

#[test]
fn archive_sweep_archives_only_old_finished_tickets() {
    let workspace = TempWorkspace::new("sweep");
    let store = TicketStore::open(workspace.path()).unwrap();
    let old = chrono::Utc::now() - chrono::Duration::days(400);
    let mut old_done = local("LOC-1", SERVICE_A);
    old_done.status = Status::Done;
    old_done.updated = old;
    let mut old_cancelled = local("LOC-2", SERVICE_A);
    old_cancelled.status = Status::Cancelled;
    old_cancelled.updated = old;
    let mut old_todo = local("LOC-3", SERVICE_A);
    old_todo.updated = old;
    let mut recent_done = local("LOC-4", SERVICE_A);
    recent_done.status = Status::Done;
    for ticket in [&old_done, &old_cancelled, &old_todo, &recent_done] {
        seed_exact(&store, ticket, false);
    }

    assert_eq!(store.archive_sweep().unwrap(), 2);
    assert_eq!(store.archive_sweep().unwrap(), 0);

    assert_eq!(
        keys(&store.list(&ListFilter::default()).unwrap()),
        ["LOC-3", "LOC-4"]
    );
    assert!(store.get("LOC-1").is_ok());
}

#[test]
fn the_sql_status_lists_are_the_finished_statuses() {
    for status in Status::ALL {
        let quoted = format!("'{}'", status.as_str());
        for sql in [SELECT_ARCHIVABLE, SELECT_PURGEABLE_TICKETS] {
            assert_eq!(
                sql.contains(&quoted),
                status.is_finished(),
                "{quoted}: {sql}"
            );
        }
    }
}

#[test]
fn list_live_drops_finished_tickets_and_the_done_label() {
    let workspace = TempWorkspace::new("live");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut done = local("LOC-1", SERVICE_A);
    done.status = Status::Done;
    seed(&store, &done);
    let mut labelled = local("LOC-2", SERVICE_A);
    labelled
        .labels
        .push(StateLabel::Done.label(&store.config().github.label_prefix));
    seed(&store, &labelled);
    seed(&store, &local("LOC-3", SERVICE_A));

    assert_eq!(
        keys(&store.list_live(&ListFilter::default()).unwrap()),
        ["LOC-3"]
    );
    assert_eq!(store.list(&ListFilter::default()).unwrap().len(), 3);
}

#[test]
fn check_service_refuses_unknown_and_accepts_with_allow_unknown() {
    let workspace = TempWorkspace::new("check-service-unknown");
    let vault = workspace.path();
    fs::create_dir_all(vault.join("Pipelines").join("aidp-viewer")).unwrap();
    fs::create_dir_all(vault.join("Knowledge").join("cheat-alerts-service")).unwrap();

    assert!(TicketStore::check_service(vault, "aidp-viewer", false).is_ok());
    assert!(TicketStore::check_service(vault, "cheat-alerts-service", false).is_ok());
    let err = TicketStore::check_service(vault, "totally-unknown", false).unwrap_err();
    assert!(err.to_string().contains("aidp-viewer"));
    assert!(err.to_string().contains("cheat-alerts-service"));
    assert!(TicketStore::check_service(vault, "totally-unknown", true).is_ok());
}

#[test]
fn check_service_refuses_reserved_names_even_with_allow_unknown() {
    let workspace = TempWorkspace::new("check-service-reserved");
    for name in ["unrouted", "archive", ".state", "_hidden", "svc/sub"] {
        let err = TicketStore::check_service(workspace.path(), name, true).unwrap_err();
        assert!(err.to_string().contains("reserved"), "{name}: {err}");
    }
}

#[test]
fn get_and_save_refuse_traversing_keys_and_services() {
    let workspace = TempWorkspace::new("poisoned");
    let store = TicketStore::open(workspace.path()).unwrap();

    assert!(store.get("../../escaped").is_err());
    assert!(!store.contains("../../escaped"));
    let mut poisoned_key = local("../../escaped", SERVICE_A);
    let err = store
        .save(&mut poisoned_key, SEED_BODY, &serde_yaml::Mapping::new())
        .unwrap_err();
    assert!(err.to_string().contains("key"), "{err}");
    let mut poisoned_service = local("LOC-1", "../..");
    let err = store
        .save(
            &mut poisoned_service,
            SEED_BODY,
            &serde_yaml::Mapping::new(),
        )
        .unwrap_err();
    assert!(err.to_string().contains("service"), "{err}");
    assert!(store.list(&ListFilter::default()).unwrap().is_empty());
}

#[test]
fn a_database_serves_one_vault_only() {
    let first = TempWorkspace::new("vault-one");
    let second = TempWorkspace::new("vault-two");
    let state = tempfile::tempdir().unwrap();
    let database = Arc::new(StateDb::open_in(state.path()).unwrap());
    TicketStore::open_with(first.path(), database.clone()).unwrap();

    let error = TicketStore::open_with(second.path(), database)
        .err()
        .unwrap();

    assert!(error.to_string().contains("serves the vault"), "{error}");
}

#[test]
fn the_config_cache_follows_the_files() {
    let workspace = TempWorkspace::new("config-cache");
    let store = TicketStore::open(workspace.path()).unwrap();
    let dir = store.config_dir().unwrap().to_path_buf();
    fs::write(dir.join("config.yaml"), "dispatcher:\n  slots: 7\n").unwrap();
    assert_eq!(
        TicketStore::open(workspace.path())
            .unwrap()
            .config()
            .dispatcher
            .slots,
        7
    );
    fs::write(
        dir.join("config.yaml"),
        "dispatcher:\n  slots: 3\nlocal:\n  key_prefix: ZED\n",
    )
    .unwrap();
    assert_eq!(
        TicketStore::open(workspace.path())
            .unwrap()
            .config()
            .dispatcher
            .slots,
        3
    );
}

const DIRTY_COUNT: &str = "SELECT COUNT(*) FROM ticket_text_dirty";
const DIRTY_KEYS: &str = "SELECT key FROM ticket_text_dirty ORDER BY key";
const CORRUPT_DATA: &str = "UPDATE tickets SET data = 'not json' WHERE key = ?1";
const CLEAR_DIRTY: &str = "DELETE FROM ticket_text_dirty";

fn dirty_keys(store: &TicketStore) -> Vec<String> {
    store
        .database
        .read(|connection| {
            let mut statement = connection.prepare(DIRTY_KEYS)?;
            let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap()
}

fn clear_dirty(store: &TicketStore) {
    store
        .database
        .write(|transaction| Ok(transaction.execute(CLEAR_DIRTY, [])?))
        .unwrap();
}

#[test]
fn only_a_new_ticket_or_a_changed_text_marks_the_ticket_text_dirty() {
    let workspace = TempWorkspace::new("text-dirty");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut ticket = local("LOC-1", SERVICE_A);
    store
        .save(&mut ticket, "first body", &serde_yaml::Mapping::new())
        .unwrap();
    assert_eq!(dirty_keys(&store), ["LOC-1"]);
    clear_dirty(&store);

    ticket.status = Status::Queued;
    store
        .save(&mut ticket, "first body", &serde_yaml::Mapping::new())
        .unwrap();
    assert!(
        dirty_keys(&store).is_empty(),
        "a status change is not a text change"
    );

    store
        .save(&mut ticket, "second body", &serde_yaml::Mapping::new())
        .unwrap();
    assert_eq!(dirty_keys(&store), ["LOC-1"]);
    clear_dirty(&store);

    ticket.summary = "a new summary".to_string();
    store
        .save(&mut ticket, "second body", &serde_yaml::Mapping::new())
        .unwrap();
    assert_eq!(dirty_keys(&store), ["LOC-1"]);
    let count: i64 = store
        .database
        .read(|connection| Ok(connection.query_row(DIRTY_COUNT, [], |row| row.get(0))?))
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn reopening_the_store_parses_the_config_files_only_once_until_they_change() {
    let workspace = TempWorkspace::new("config-parse-once");
    let first = TicketStore::open(workspace.path()).unwrap();
    let dir = first.config_dir().unwrap().to_path_buf();
    let config_path = dir.join("config.yaml");
    let parses = || {
        *crate::config::CONFIG_PARSES
            .lock()
            .unwrap()
            .get(&dir)
            .unwrap_or(&0)
    };
    let warmed = parses();

    for _ in 0..20 {
        TicketStore::open(workspace.path()).unwrap();
        crate::config::load(workspace.path());
    }
    assert_eq!(parses(), warmed);

    fs::write(&config_path, "local:\n  key_prefix: NEW\n").unwrap();
    let changed = TicketStore::open(workspace.path()).unwrap();
    assert_eq!(changed.config().local.key_prefix, "NEW");
    assert!(parses() > warmed);
}

#[test]
fn a_recorded_vault_is_accepted_in_every_spelling_of_the_same_path() {
    let vault = TempWorkspace::new("vault-spelling");
    let table = [
        (r"\\?\C:\Users\me\Vault", r"C:\Users\me\Vault"),
        (r"C:\Users\me\Vault", r"\\?\C:\Users\me\Vault"),
        (r"\\?\UNC\srv\share\Vault", r"\\srv\share\Vault"),
        (r"\\srv\share\Vault", r"\\?\UNC\srv\share\Vault"),
        (r"C:\Users\me\Vault\", r"c:/users/ME/vault"),
    ];
    for (recorded, asked) in table {
        let state = tempfile::tempdir().unwrap();
        let database = Arc::new(StateDb::open_in(state.path()).unwrap());
        database
            .write(|transaction| {
                aidp_state::meta::meta_set(transaction, "vault_root", recorded)?;
                Ok(())
            })
            .unwrap();
        crate::state_access::prepare(vault.path(), Path::new(asked), database)
            .unwrap_or_else(|error| panic!("{recorded} asked as {asked}: {error:#}"));
    }
    let state = tempfile::tempdir().unwrap();
    let database = Arc::new(StateDb::open_in(state.path()).unwrap());
    database
        .write(|transaction| {
            aidp_state::meta::meta_set(transaction, "vault_root", r"C:\Users\me\Vault")?;
            Ok(())
        })
        .unwrap();
    let error =
        crate::state_access::prepare(vault.path(), Path::new(r"\\?\C:\Users\me\Vault2"), database)
            .err()
            .unwrap();
    assert!(error.to_string().contains("serves the vault"), "{error}");
}

#[test]
fn archive_sweep_skips_a_row_whose_data_is_not_json() {
    let workspace = TempWorkspace::new("sweep-corrupt");
    let store = TicketStore::open(workspace.path()).unwrap();
    let mut broken = local("LOC-1", SERVICE_A);
    broken.status = Status::Done;
    broken.updated = chrono::Utc::now() - chrono::Duration::days(400);
    seed_exact(&store, &broken, false);
    store
        .database
        .write(|transaction| Ok(transaction.execute(CORRUPT_DATA, ["LOC-1"])?))
        .unwrap();
    assert_eq!(store.archive_sweep().unwrap(), 0);
}

#[test]
fn a_failing_database_is_an_error_not_an_empty_answer() {
    let workspace = TempWorkspace::new("broken-store");
    let store = TicketStore::open(workspace.path()).unwrap();
    store
        .database()
        .write(|transaction| {
            transaction.execute("ALTER TABLE tickets RENAME TO gone", [])?;
            transaction.execute("ALTER TABLE meta RENAME TO gone_too", [])?;
            Ok(())
        })
        .unwrap();

    assert!(store.list(&ListFilter::default()).is_err());
    assert!(store.find_by_pr(SERVICE_A, 1).is_err());
    assert!(store.bug_keys().is_err());
    assert!(store.statuses_of(&["LOC-1".to_string()]).is_err());
    assert!(
        crate::state_access::load_document::<serde_json::Value>(workspace.path(), "any").is_err()
    );
}
