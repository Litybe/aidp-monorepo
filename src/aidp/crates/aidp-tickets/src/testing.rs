//! Helpers for the tests of this crate and of its dependents: seeding tickets and writing the
//! hand-edited config files of a vault's state directory, always through the store.

use crate::model::{Source, Ticket};
use crate::store::TicketStore;
use std::path::Path;

/// Body of a seeded ticket unless the test gives one.
pub const DEFAULT_BODY: &str = "# body\n";

/// A local `todo` ticket of `service` with `key`, created now.
pub fn sample_ticket(key: &str, service: &str) -> Ticket {
    Ticket::new(
        key,
        Source::Local,
        format!("Ticket {key}"),
        service,
        chrono::Utc::now(),
    )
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
    let database = aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(state_dir))
        .expect("open the state database");
    aidp_state::vault_binding::bind_vault(vault_root, database);
}

/// Replaces `config.yaml` of the vault's state directory.
pub fn write_config(vault_root: &Path, text: &str) {
    let file = crate::state_access::config_file(vault_root).expect("resolve config.yaml");
    std::fs::write(file, text).expect("write config.yaml");
}

/// Replaces `routing.yaml` of the vault's state directory.
pub fn write_routing(vault_root: &Path, text: &str) {
    let file = crate::state_access::routing_file(vault_root).expect("resolve routing.yaml");
    std::fs::write(file, text).expect("write routing.yaml");
}
