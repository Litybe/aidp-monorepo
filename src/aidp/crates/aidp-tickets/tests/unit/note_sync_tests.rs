use super::*;
use crate::model::Status;
use crate::models::constants::sql::{MARK_ARCHIVED, SELECT_TICKET_REVISION, UPDATE_SERVICE};
use crate::models::constants::state_keys::{
    META_JOURNAL_REPAIRED, META_NOTE_HASHES_RECOVERED, META_TICKETS_IMPORTED,
};
use crate::store::{ListFilter, TicketStore};
use aidp_testkit::TempWorkspace;
use std::fs;
use std::sync::Arc;

const NOTE_A: &str = include_str!("../fixtures/legacy_todo/live_a.md");
const NOTE_B: &str = include_str!("../fixtures/legacy_todo/live_b.md");
const BROKEN: &str = include_str!("../fixtures/legacy_todo/broken.md");
const SERVICE: &str = "PixelHood";

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn database(workspace: &TempWorkspace) -> Arc<StateDb> {
    Arc::new(StateDb::open_in(&workspace.path().join("state")).unwrap())
}

fn vault(workspace: &TempWorkspace) -> std::path::PathBuf {
    let vault = workspace.path().join("vault");
    write(&vault.join("TODO").join(SERVICE).join("GH-378.md"), NOTE_A);
    vault
}

#[test]
fn a_wrong_vault_path_records_nothing_and_a_later_real_vault_still_imports() {
    let workspace = TempWorkspace::new("wrong-vault");
    let database = database(&workspace);
    let missing = workspace.path().join("nowhere");
    let store = TicketStore::open_with(&missing, database.clone()).unwrap();
    assert!(store.list(&ListFilter::default()).is_empty());
    for key in ["vault_root", "tickets_imported", "tickets_import_report"] {
        let found = database
            .read(|connection| Ok(meta_get(connection, key)?))
            .unwrap();
        assert_eq!(found, None, "{key}");
    }
    let real = vault(&workspace);
    let store = TicketStore::open_with(&real, database).unwrap();
    assert_eq!(store.get("GH-378").unwrap().0.status, Status::Done);
}

#[test]
fn a_database_bound_to_another_vault_names_the_rebind_command() {
    let workspace = TempWorkspace::new("rebind-hint");
    let database = database(&workspace);
    let first = vault(&workspace);
    TicketStore::open_with(&first, database.clone()).unwrap();
    let second = workspace.path().join("moved");
    fs::create_dir_all(&second).unwrap();
    let refusal = TicketStore::open_with(&second, database).err().unwrap();
    assert!(format!("{refusal:#}").contains("aidp state rebind --vault"));
}

fn summary_of(store: &TicketStore, key: &str) -> String {
    store.get(key).unwrap().0.summary
}

fn revision_of(database: &StateDb, key: &str) -> i64 {
    database
        .read(|connection| {
            Ok(connection.query_row(SELECT_TICKET_REVISION, [key], |row| row.get(0))?)
        })
        .unwrap()
}

fn assert_same_answer(database: &StateDb, vault: &Path) -> NoteSync {
    let planned = sync(database, vault, false).unwrap();
    let applied = sync(database, vault, true).unwrap();
    let paths = |outcome: &NoteSync| -> Vec<(String, String)> {
        outcome
            .conflicts
            .iter()
            .map(|issue| (issue.path.clone(), issue.reason.clone()))
            .collect()
    };
    assert_eq!(paths(&planned), paths(&applied));
    assert_eq!(planned.imported, applied.imported);
    applied
}

#[test]
fn a_note_added_after_the_import_is_inserted_and_an_edited_one_is_a_conflict() {
    let workspace = TempWorkspace::new("note-sync");
    let database = database(&workspace);
    let vault = vault(&workspace);
    TicketStore::open_with(&vault, database.clone()).unwrap();
    assert!(sync(&database, &vault, false).unwrap().imported.is_empty());

    write(&vault.join("TODO").join(SERVICE).join("GH-389.md"), NOTE_B);
    let edited = NOTE_A.replace("test en échec", "test edité à la main");
    write(&vault.join("TODO").join(SERVICE).join("GH-378.md"), &edited);

    let planned = sync(&database, &vault, false).unwrap();
    assert_eq!(planned.imported.len(), 1);
    assert_eq!(planned.conflicts.len(), 1);
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    assert!(store.get("GH-389").is_err());

    let applied = sync(&database, &vault, true).unwrap();
    assert_eq!(applied.conflicts.len(), 1);
    assert_eq!(store.get("GH-389").unwrap().0.key, "GH-389");
    assert!(!summary_of(&store, "GH-378").contains("edité"));
    assert!(sync(&database, &vault, true).unwrap().imported.is_empty());
}

#[test]
fn a_database_edit_that_never_bumped_the_revision_is_not_overwritten_by_an_edited_note() {
    let workspace = TempWorkspace::new("note-old-revision");
    let database = database(&workspace);
    let vault = vault(&workspace);
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    store
        .update("GH-378", |ticket, _, _| {
            ticket.summary = "edited in the database".to_string();
            Ok(())
        })
        .unwrap();
    database
        .write(|transaction| {
            transaction.execute("UPDATE tickets SET revision = 1", [])?;
            Ok(())
        })
        .unwrap();
    let edited = NOTE_A.replace("test en échec", "test edité à la main");
    write(&vault.join("TODO").join(SERVICE).join("GH-378.md"), &edited);
    let outcome = assert_same_answer(&database, &vault);
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(summary_of(&store, "GH-378"), "edited in the database");
}

#[test]
fn archiving_and_moving_a_ticket_bump_its_revision() {
    let workspace = TempWorkspace::new("note-revision-bump");
    let database = database(&workspace);
    let vault = vault(&workspace);
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    let before = revision_of(&database, "GH-378");
    database
        .write(|transaction| {
            transaction.execute(MARK_ARCHIVED, ["GH-378"])?;
            transaction.execute(UPDATE_SERVICE, ["GH-378", "Other"])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(revision_of(&database, "GH-378"), before + 2);
    drop(store);
}

#[test]
fn a_note_reusing_the_key_of_a_ticket_the_application_created_never_overwrites_it() {
    let workspace = TempWorkspace::new("note-app-created");
    let database = database(&workspace);
    let vault = vault(&workspace);
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    let (mut ticket, body, extra) = store.get("GH-378").unwrap();
    ticket.key = "LOC-50".to_string();
    ticket.summary = "created by the app".to_string();
    store.save(&mut ticket, &body, &extra).unwrap();
    let reused = NOTE_A.replace("key: GH-378", "key: LOC-50");
    write(&vault.join("TODO").join(SERVICE).join("LOC-50.md"), &reused);
    let outcome = assert_same_answer(&database, &vault);
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(summary_of(&store, "LOC-50"), "created by the app");
}

#[test]
fn a_key_present_live_and_archived_keeps_the_live_ticket_and_reports_the_other_note() {
    let workspace = TempWorkspace::new("note-duplicate");
    let database = database(&workspace);
    let vault = vault(&workspace);
    let stale = NOTE_A.replace("test en échec", "copie périmée");
    write(
        &vault
            .join("TODO")
            .join(SERVICE)
            .join("archive")
            .join("GH-378.md"),
        &stale,
    );
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    let live = summary_of(&store, "GH-378");
    assert!(live.contains("test en échec"));
    let outcome = assert_same_answer(&database, &vault);
    assert_eq!(outcome.conflicts.len(), 1);
    assert!(outcome.conflicts[0].path.contains("archive"));
    assert_eq!(summary_of(&store, "GH-378"), live);
}

#[test]
fn an_identical_note_is_not_a_conflict_and_a_note_without_a_record_is() {
    let workspace = TempWorkspace::new("note-identical");
    let database = database(&workspace);
    let vault = vault(&workspace);
    TicketStore::open_with(&vault, database.clone()).unwrap();
    assert!(assert_same_answer(&database, &vault).conflicts.is_empty());
    database
        .write(|transaction| {
            transaction.execute("DELETE FROM ticket_imported_notes", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(assert_same_answer(&database, &vault).conflicts.len(), 1);
}

#[test]
fn a_note_that_failed_to_parse_is_kept_in_the_report_until_it_is_fixed() {
    let workspace = TempWorkspace::new("note-retry");
    let database = database(&workspace);
    let vault = vault(&workspace);
    let broken = vault.join("TODO").join(SERVICE).join("broken.md");
    write(&broken, BROKEN);
    TicketStore::open_with(&vault, database.clone()).unwrap();
    assert_eq!(unreadable_count(&database), 1);
    assert_eq!(sync(&database, &vault, true).unwrap().unreadable.len(), 1);
    assert_eq!(unreadable_count(&database), 1);

    write(&broken, &NOTE_B.replace("GH-389", "GH-390"));
    let outcome = sync(&database, &vault, true).unwrap();
    assert!(outcome.unreadable.is_empty());
    assert_eq!(outcome.imported.len(), 1);
    assert_eq!(unreadable_count(&database), 0);
}

const LEGACY_SCHEMA_VERSION: usize = 8;
const LEGACY_INSERT_TICKET: &str = "INSERT INTO tickets (key, service, status, source, issue_type, priority_rank, summary, body, extra, data, archived, created_at_ms, updated_at_ms) VALUES (?1, ?2, ?3, ?4, 'Task', 2, ?5, ?6, ?7, ?8, ?9, 1, 1)";

/// A state database of an earlier build: migrations 1 to 8 applied by hand, the notes imported
/// with their hash recorded in the version 8 table (keyed by ticket key).
fn legacy_database_with_hashes(workspace: &TempWorkspace, vault: &Path) -> std::path::PathBuf {
    let file = aidp_state::db_path(&workspace.path().join("state"));
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut connection = rusqlite::Connection::open(&file).unwrap();
    for script in aidp_state::models::constants::schema::MIGRATIONS
        .iter()
        .take(LEGACY_SCHEMA_VERSION)
    {
        connection.execute_batch(script).unwrap();
    }
    connection
        .pragma_update(None, "user_version", LEGACY_SCHEMA_VERSION)
        .unwrap();
    let transaction = connection.transaction().unwrap();
    for (path, archived) in legacy_notes(&vault.join("TODO")).0 {
        let (ticket, body, extra, text) = read_note(&path).unwrap();
        transaction
            .execute(
                LEGACY_INSERT_TICKET,
                rusqlite::params![
                    ticket.key,
                    ticket.service,
                    ticket.status.as_str(),
                    ticket.source.as_str(),
                    ticket.summary,
                    body,
                    if extra.is_empty() {
                        String::new()
                    } else {
                        serde_yaml::to_string(&extra).unwrap()
                    },
                    serde_json::to_string(&ticket).unwrap(),
                    archived,
                ],
            )
            .unwrap();
        transaction
            .execute(
                "INSERT INTO ticket_imported_notes (key, path, content_hash, archived, imported_at_ms) VALUES (?1, ?2, ?3, ?4, 1)",
                rusqlite::params![ticket.key, path.display().to_string(), sha256_hex(&text), archived],
            )
            .unwrap();
    }
    let recorded_root = aidp_state::vault_binding::normalize(vault)
        .display()
        .to_string();
    for (key, value) in [
        (META_TICKETS_IMPORTED, "2026-11-10T00:00:00Z"),
        (META_JOURNAL_REPAIRED, "2026-11-10T00:00:00Z"),
        ("vault_root", recorded_root.as_str()),
    ] {
        transaction.execute(UPSERT_META, [key, value]).unwrap();
    }
    transaction.commit().unwrap();
    file
}

#[test]
fn recorded_hashes_survive_the_migration_to_the_path_keyed_table() {
    let workspace = TempWorkspace::new("note-migrate-hashes");
    let vault = vault(&workspace);
    write(&vault.join("TODO").join(SERVICE).join("GH-389.md"), NOTE_B);
    let file = legacy_database_with_hashes(&workspace, &vault);
    let database = Arc::new(StateDb::open(&file).unwrap());
    TicketStore::open_with(&vault, database.clone()).unwrap();
    let kept: i64 = database
        .read(|connection| {
            Ok(
                connection.query_row("SELECT COUNT(*) FROM ticket_imported_notes", [], |row| {
                    row.get(0)
                })?,
            )
        })
        .unwrap();
    assert_eq!(kept, 2);
    assert!(assert_same_answer(&database, &vault).conflicts.is_empty());
    let edited = NOTE_A.replace("test en échec", "test edité à la main");
    write(&vault.join("TODO").join(SERVICE).join("GH-378.md"), &edited);
    assert_eq!(assert_same_answer(&database, &vault).conflicts.len(), 1);
}

fn lose_the_hashes(database: &StateDb) {
    database
        .write(|transaction| {
            transaction.execute("DELETE FROM ticket_imported_notes", [])?;
            transaction.execute(
                "DELETE FROM meta WHERE key = ?1",
                [META_NOTE_HASHES_RECOVERED],
            )?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn hashes_lost_by_the_old_migration_are_recovered_only_for_untouched_notes() {
    let workspace = TempWorkspace::new("note-recover-hashes");
    let vault = vault(&workspace);
    write(&vault.join("TODO").join(SERVICE).join("GH-389.md"), NOTE_B);
    let database = database(&workspace);
    TicketStore::open_with(&vault, database.clone()).unwrap();
    lose_the_hashes(&database);
    drop(database);
    let reopened = Arc::new(StateDb::open_in(&workspace.path().join("state")).unwrap());
    TicketStore::open_with(&vault, reopened.clone()).unwrap();
    assert!(assert_same_answer(&reopened, &vault).conflicts.is_empty());
}

#[test]
fn recovery_leaves_a_modified_database_row_a_conflict() {
    let workspace = TempWorkspace::new("note-recover-modified");
    let vault = vault(&workspace);
    write(&vault.join("TODO").join(SERVICE).join("GH-389.md"), NOTE_B);
    let database = database(&workspace);
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    store
        .update("GH-378", |ticket, _, _| {
            ticket.summary = "edited in the database".to_string();
            Ok(())
        })
        .unwrap();
    database
        .write(|transaction| {
            transaction.execute("UPDATE tickets SET revision = 1", [])?;
            Ok(())
        })
        .unwrap();
    lose_the_hashes(&database);
    drop(store);
    drop(database);
    let reopened = Arc::new(StateDb::open_in(&workspace.path().join("state")).unwrap());
    TicketStore::open_with(&vault, reopened.clone()).unwrap();
    let outcome = assert_same_answer(&reopened, &vault);
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].key.as_deref(), Some("GH-378"));
}

#[test]
fn recovery_leaves_a_row_with_a_bumped_revision_a_conflict_and_runs_once() {
    let workspace = TempWorkspace::new("note-recover-revision");
    let vault = vault(&workspace);
    let database = database(&workspace);
    TicketStore::open_with(&vault, database.clone()).unwrap();
    database
        .write(|transaction| {
            transaction.execute("UPDATE tickets SET revision = 2", [])?;
            Ok(())
        })
        .unwrap();
    lose_the_hashes(&database);
    drop(database);
    let reopened = Arc::new(StateDb::open_in(&workspace.path().join("state")).unwrap());
    TicketStore::open_with(&vault, reopened.clone()).unwrap();
    assert_eq!(assert_same_answer(&reopened, &vault).conflicts.len(), 1);
    let marker = reopened
        .read(|connection| Ok(meta_get(connection, META_NOTE_HASHES_RECOVERED)?))
        .unwrap();
    assert!(marker.is_some());
}

fn run_sql(database: &StateDb, sql: &'static str) {
    database
        .write(|transaction| Ok(transaction.execute_batch(sql)?))
        .unwrap();
}

#[test]
fn a_note_whose_row_cannot_be_written_is_reported_and_skipped_and_the_import_commits() {
    let workspace = TempWorkspace::new("note-bad-row");
    let vault = vault(&workspace);
    write(&vault.join("TODO").join(SERVICE).join("GH-389.md"), NOTE_B);
    let database = database(&workspace);
    run_sql(
        &database,
        "CREATE TRIGGER refuse BEFORE INSERT ON tickets WHEN new.key = 'GH-389' BEGIN SELECT RAISE(ABORT, 'refused row'); END",
    );
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    assert!(store.get("GH-378").is_ok());
    assert!(store.get("GH-389").is_err());
    assert_eq!(unreadable_count(&database), 1);
    let imported = database
        .read(|connection| Ok(meta_get(connection, META_TICKETS_IMPORTED)?))
        .unwrap();
    assert!(imported.is_some());
}

#[test]
fn a_ticket_import_failing_three_times_the_same_way_is_given_up_until_a_retry() {
    let workspace = TempWorkspace::new("note-give-up");
    let vault = vault(&workspace);
    let database = database(&workspace);
    run_sql(
        &database,
        "CREATE TRIGGER no_marker BEFORE INSERT ON meta WHEN new.key = 'tickets_imported' BEGIN SELECT RAISE(ABORT, 'no marker'); END",
    );
    for _ in 0..aidp_state::models::constants::import_state::FAILURE_LIMIT {
        assert!(TicketStore::open_with(&vault, database.clone()).is_err());
    }
    assert_eq!(
        aidp_state::import_state::failures(&database).unwrap().len(),
        1
    );
    assert!(TicketStore::open_with(&vault, database.clone()).is_ok());
    run_sql(&database, "DROP TRIGGER no_marker");
    assert_eq!(
        aidp_state::import_state::clear_failures(&database).unwrap(),
        1
    );
    drop(database);
    let retried = Arc::new(StateDb::open_in(&workspace.path().join("state")).unwrap());
    let store = TicketStore::open_with(&vault, retried).unwrap();
    assert!(store.get("GH-378").is_ok());
}
