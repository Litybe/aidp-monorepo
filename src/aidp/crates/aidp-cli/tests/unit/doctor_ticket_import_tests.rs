use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

const BROKEN_NOTE: &str = "not a ticket note";

#[test]
fn notes_that_failed_to_import_are_counted_in_the_check_and_name_the_retry_command() {
    let workspace = TempWorkspace::new("doctor-ticket-import");
    let vault = workspace.child("vault");
    std::fs::create_dir_all(vault.join("TODO").join("svc")).unwrap();
    std::fs::write(vault.join("TODO").join("svc").join("LOC-1.md"), BROKEN_NOTE).unwrap();
    let _state = aidp_state::vault_binding::IsolatedState::bind(&vault).unwrap();
    assert!(ticket_import_check(&vault.display().to_string()).is_none());
    aidp_tickets::store::TicketStore::open(&vault).unwrap();

    let check = ticket_import_check(&vault.display().to_string()).expect("one failed note");

    assert!(check.ok, "non-blocking");
    assert!(check.detail.starts_with("1 legacy ticket note"));
    assert!(check.fix.unwrap().contains("aidp ticket import --retry"));
}

#[test]
fn an_import_given_up_is_named_in_a_check_with_the_retry_command() {
    let workspace = TempWorkspace::new("doctor-import-given-up");
    let vault = workspace.child("vault");
    std::fs::create_dir_all(&vault).unwrap();
    let _state = aidp_state::vault_binding::IsolatedState::bind(&vault).unwrap();
    assert!(import_given_up_check(&vault.display().to_string()).is_none());
    let (database, _) = aidp_state::vault_binding::resolve_for_vault(&vault).unwrap();
    for _ in 0..aidp_state::models::constants::import_state::FAILURE_LIMIT {
        aidp_state::import_state::note_failure(&database, "flows:/vault", "disk full", &[])
            .unwrap();
    }

    let check = import_given_up_check(&vault.display().to_string()).expect("one import given up");

    assert!(check.ok, "non-blocking");
    assert!(check.detail.contains("flows:/vault"));
    assert!(check.fix.unwrap().contains("aidp state import --retry"));
}
