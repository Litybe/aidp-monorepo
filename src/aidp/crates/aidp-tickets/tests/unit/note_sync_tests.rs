use super::*;
use crate::model::Status;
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
    let store = TicketStore::open_with(&real, database.clone()).unwrap();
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

#[test]
fn a_note_added_or_edited_after_the_import_is_found_and_taken_over() {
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
    assert_eq!(planned.refreshed.len(), 1);
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    assert!(store.get("GH-389").is_err());

    sync(&database, &vault, true).unwrap();
    assert_eq!(store.get("GH-389").unwrap().0.key, "GH-389");
    assert!(store.get("GH-378").unwrap().0.summary.contains("edité"));
    assert!(sync(&database, &vault, true).unwrap().imported.is_empty());
}

#[test]
fn a_note_edited_while_the_database_ticket_changed_too_is_a_conflict_and_kept_out() {
    let workspace = TempWorkspace::new("note-conflict");
    let database = database(&workspace);
    let vault = vault(&workspace);
    let store = TicketStore::open_with(&vault, database.clone()).unwrap();
    store
        .update("GH-378", |ticket, _, _| {
            ticket.summary = "changed in the app".to_string();
            Ok(())
        })
        .unwrap();
    let edited = NOTE_A.replace("test en échec", "test edité à la main");
    write(&vault.join("TODO").join(SERVICE).join("GH-378.md"), &edited);

    let outcome = sync(&database, &vault, true).unwrap();
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(store.get("GH-378").unwrap().0.summary, "changed in the app");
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
