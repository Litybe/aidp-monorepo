//! Helpers for the tests of this crate and of its dependents: seeding tickets and writing the
//! hand-edited config files of a vault's state directory, always through the store.

use crate::model::{Autopilot, IssueType, Priority, Source, Status, Ticket};
use crate::store::TicketStore;
use std::path::Path;

/// Body of a seeded ticket unless the test gives one.
pub const DEFAULT_BODY: &str = "# body\n";

/// A local `todo` ticket of `service` with `key`, created now.
pub fn sample_ticket(key: &str, service: &str) -> Ticket {
    let now = chrono::Utc::now();
    Ticket {
        key: key.to_string(),
        source: Source::Local,
        r#type: IssueType::Task,
        summary: format!("Ticket {key}"),
        status: Status::Todo,
        priority: Priority::Medium,
        priority_rank: 0,
        service: service.to_string(),
        template: None,
        track: None,
        labels: Vec::new(),
        components: Vec::new(),
        epic: None,
        assignee: None,
        created: now,
        updated: now,
        github: None,
        route: None,
        flow: None,
        milestone: None,
        autopilot: Autopilot::default(),
        tags: Vec::new(),
    }
}

/// Writes `ticket` and `body` into the store of `vault_root` exactly as given (`updated` included).
pub fn seed_ticket(vault_root: &Path, ticket: &Ticket, body: &str) {
    let store = TicketStore::open(vault_root).expect("open the ticket store");
    let mut exact = ticket.clone();
    exact.recompute_derived();
    store
        .restore(&exact, body, &serde_yaml::Mapping::new(), false)
        .expect("seed a ticket");
}

/// Makes the daemon state directory `state_dir` the one `vault_root` resolves to, as a daemon
/// serving that state directory would, so tickets can be seeded before it starts.
pub fn bind_state_dir(vault_root: &Path, state_dir: &Path) {
    let database = aidp_state::StateDb::shared(&aidp_state::db_path(state_dir))
        .expect("open the state database");
    aidp_state::bind_vault(vault_root, database);
}

/// Replaces `config.yaml` of the vault's state directory.
pub fn write_config(vault_root: &Path, text: &str) {
    let file = crate::config::config_file(vault_root).expect("resolve config.yaml");
    std::fs::write(file, text).expect("write config.yaml");
}

/// Replaces `routing.yaml` of the vault's state directory.
pub fn write_routing(vault_root: &Path, text: &str) {
    let file = crate::config::routing_file(vault_root).expect("resolve routing.yaml");
    std::fs::write(file, text).expect("write routing.yaml");
}
