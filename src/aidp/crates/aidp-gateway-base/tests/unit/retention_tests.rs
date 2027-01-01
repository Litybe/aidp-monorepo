use super::*;
use aidp_core::models::system_settings::SystemSettings;
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_tickets::model::{Source, Status, Ticket};
use aidp_tickets::store::TicketStore;

const DAY_MS: i64 = 86_400_000;

fn settings_with(days: u32) -> SystemSettings {
    let mut settings = SystemSettings::default();
    settings.gateway.detail_retention_days = days;
    settings
}

fn finished(key: &str) -> Ticket {
    let mut ticket: Ticket = serde_json::from_value(serde_json::json!({
        "key": key, "source": "local", "type": "Task", "summary": "A summary", "status": "done",
        "priority": "Medium", "priority_rank": 3, "service": "svc",
        "created": "2026-11-10T09:36:33Z", "updated": "2026-11-10T09:36:33Z"
    }))
    .unwrap();
    ticket.source = Source::Local;
    ticket.status = Status::Done;
    ticket
}

#[test]
fn the_cutoff_follows_the_setting_and_is_none_at_zero() {
    aidp_core::settings::install(settings_with(0));
    assert!(detail_cutoff().is_none());
    aidp_core::settings::install(settings_with(10));
    let cutoff = detail_cutoff().unwrap();
    let age = Utc::now() - cutoff;
    assert_eq!(age.num_days(), 10);
}

#[test]
fn archived_tickets_are_purged_by_the_setting_and_never_when_it_is_zero() {
    let workspace = TempWorkspace::new("retention-tickets");
    let store = TicketStore::open(workspace.path()).unwrap();
    let now_ms = Utc::now().timestamp_millis();
    for (key, age_days) in [("LOC-1", 40), ("LOC-2", 20)] {
        store
            .restore(&finished(key), "body", &serde_yaml::Mapping::new(), true)
            .unwrap();
        store
            .database()
            .write(|transaction| {
                transaction.execute(
                    "UPDATE tickets SET archived_at_ms = ?2 WHERE key = ?1",
                    rusqlite::params![key, now_ms - age_days * DAY_MS],
                )?;
                Ok(())
            })
            .unwrap();
    }
    aidp_core::settings::install(settings_with(0));
    purge_archived_tickets(store.database());
    assert!(!store.detail_purged("LOC-1").unwrap());

    aidp_core::settings::install(settings_with(30));
    purge_archived_tickets(store.database());

    assert!(store.detail_purged("LOC-1").unwrap());
    assert!(!store.detail_purged("LOC-2").unwrap());
    assert_eq!(store.get("LOC-2").unwrap().1, "body");
}
