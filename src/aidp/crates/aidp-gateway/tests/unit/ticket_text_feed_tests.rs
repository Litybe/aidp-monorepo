use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_tickets::model::{Source, Ticket};
use aidp_tickets::store::TicketStore;

const SERVICE: &str = "svc";
const BODY: &str = "first body";

fn saved_store(workspace: &TempWorkspace) -> (TicketStore, std::sync::Arc<StateDb>) {
    let store = TicketStore::open(workspace.path()).unwrap();
    let database = aidp_state::vault_binding::resolve_for_vault(workspace.path())
        .unwrap()
        .0;
    (store, database)
}

fn ticket(key: &str) -> Ticket {
    let mut ticket: Ticket = serde_json::from_value(serde_json::json!({
        "key": key, "source": "local", "type": "Task", "summary": "A summary", "status": "todo",
        "priority": "Medium", "priority_rank": 3, "service": SERVICE,
        "created": "2026-11-10T09:36:33Z", "updated": "2026-11-10T09:36:33Z"
    }))
    .unwrap();
    ticket.source = Source::Local;
    ticket
}

#[test]
fn a_saved_ticket_waits_until_the_feed_clears_it() {
    let workspace = TempWorkspace::new("ticket-feed-clear");
    let (store, database) = saved_store(&workspace);
    assert!(!has_pending(&database));
    let mut one = ticket("LOC-1");
    store
        .save(&mut one, BODY, &serde_yaml::Mapping::new())
        .unwrap();

    assert!(has_pending(&database));
    let batch = read_batch(&database, 10).unwrap();
    assert_eq!(batch.len(), 1);
    let text = batch[0].text.clone().unwrap();
    assert_eq!((text.service.as_str(), text.body.as_str()), (SERVICE, BODY));
    clear(&database, &batch).unwrap();
    assert!(!has_pending(&database));
}

#[test]
fn a_text_edited_while_it_was_being_indexed_stays_pending() {
    let workspace = TempWorkspace::new("ticket-feed-race");
    let (store, database) = saved_store(&workspace);
    let mut one = ticket("LOC-1");
    store
        .save(&mut one, BODY, &serde_yaml::Mapping::new())
        .unwrap();
    let batch = read_batch(&database, 10).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    store
        .save(&mut one, "edited meanwhile", &serde_yaml::Mapping::new())
        .unwrap();
    clear(&database, &batch).unwrap();
    let again = read_batch(&database, 10).unwrap();
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].text.as_ref().unwrap().body, "edited meanwhile");
}

#[test]
fn every_existing_ticket_is_queued_once() {
    let workspace = TempWorkspace::new("ticket-feed-seed");
    let (store, database) = saved_store(&workspace);
    for key in ["LOC-1", "LOC-2"] {
        let mut one = ticket(key);
        store
            .save(&mut one, BODY, &serde_yaml::Mapping::new())
            .unwrap();
    }
    let batch = read_batch(&database, 10).unwrap();
    clear(&database, &batch).unwrap();
    assert!(!has_pending(&database));

    assert!(seed_once(&database).unwrap());
    assert_eq!(read_batch(&database, 10).unwrap().len(), 2);
    clear(&database, &read_batch(&database, 10).unwrap()).unwrap();
    assert!(!seed_once(&database).unwrap());
    assert!(!has_pending(&database));
}

#[test]
fn a_deleted_ticket_has_no_text() {
    let workspace = TempWorkspace::new("ticket-feed-gone");
    let (_store, database) = saved_store(&workspace);
    database
        .write(|transaction| {
            transaction.execute(
                "INSERT INTO ticket_text_dirty (key, queued_at_ms) VALUES ('GONE-1', 5)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let batch = read_batch(&database, 10).unwrap();
    assert_eq!(batch.len(), 1);
    assert!(batch[0].text.is_none());
}

#[test]
fn a_purged_ticket_has_no_text_so_the_index_keeps_what_it_knows() {
    let workspace = TempWorkspace::new("ticket-feed-purged");
    let (store, database) = saved_store(&workspace);
    let mut one = ticket("LOC-1");
    one.status = aidp_tickets::model::Status::Done;
    store
        .restore(&one, BODY, &serde_yaml::Mapping::new(), true)
        .unwrap();
    clear(&database, &read_batch(&database, 10).unwrap()).unwrap();
    database
        .write(|transaction| {
            transaction.execute("UPDATE tickets SET archived_at_ms = 1", [])?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        aidp_tickets::ticket_purge::purge_details(&database, i64::MAX, 10).unwrap(),
        1
    );
    assert!(!has_pending(&database));

    store
        .update("LOC-1", |ticket, _, _| {
            ticket.summary = "A new summary".to_string();
            Ok(())
        })
        .unwrap();

    let batch = read_batch(&database, 10).unwrap();
    assert_eq!(batch.len(), 1);
    assert_eq!(batch[0].text, None);
}
