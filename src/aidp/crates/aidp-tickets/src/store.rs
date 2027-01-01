//! `TicketStore`: the ticket gateway over the state database (SQLite). Tickets, their text and
//! their journal live in the database; nothing here walks the vault. The vault is only read to
//! know which services exist (`Pipelines/`, `Knowledge/`) and, once, to import a legacy
//! `TODO/` tree.

use crate::config::{self, Config, Routing};
use crate::ledger::{self, Event};
use crate::model::{Actor, Source, Status, Ticket};
use crate::models::constants::cli::UNROUTED_SERVICE;
use crate::models::constants::sql::{
    MARK_ARCHIVED, MAX_KEY_NUMBER, SELECT_ALL_KEYS, SELECT_ARCHIVABLE, SELECT_BUG_KEYS,
    SELECT_BY_PR, SELECT_LATEST_UPDATE, SELECT_TICKET_PURGED,
};
use crate::models::constants::state_keys::{LEGACY_ARCHIVE_DIR, META_COUNTER};
use crate::models::enums::{StateLabel, TicketError};
use crate::models::local_ticket::LocalTicket;
use crate::models::ticket_child::TicketChild;
use crate::state_access;
use crate::{note, safe_name, ticket_rows};
use aidp_state::meta::{meta_get, meta_set};
use aidp_state::StateDb;
use aidp_util::names::{CONFIG_YAML_FILE, KNOWLEDGE_DIR, PIPELINES_DIR, ROUTING_FILE, STATE_DIR};
use aidp_util::sync::lock;
use rusqlite::OptionalExtension;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::SystemTime;

/// Keys looked up per statement by [`TicketStore::statuses_of`].
const STATUS_CHUNK: usize = 400;

/// Service names that can never be a real service, whatever `--allow-unknown-service` says.
const RESERVED_SERVICE_NAMES: &[&str] = &[UNROUTED_SERVICE, LEGACY_ARCHIVE_DIR, STATE_DIR];

/// Names the read that failed, keeping its cause.
pub(crate) fn read_failed(what: impl Into<String>) -> impl FnOnce(anyhow::Error) -> TicketError {
    let what = what.into();
    |source| TicketError::Read { what, source }
}

/// `read`, else the empty value and one warning, for a caller that carries on without it.
pub fn or_warn<T: Default>(read: Result<T, TicketError>) -> T {
    read.unwrap_or_else(|error| {
        tracing::warn!("{:#}", anyhow::Error::new(error));
        T::default()
    })
}

/// The gateway over the ticket tables of the state database. Holds no ticket in memory across
/// calls; the two YAML config files are cached by their modification stamp.
pub struct TicketStore {
    vault_root: PathBuf,
    database: Arc<StateDb>,
    config_dir: Option<PathBuf>,
    config: Config,
    routing: Routing,
}

/// Filter for [`TicketStore::list`]; every set field is pushed into the SQL query.
#[derive(Debug, Clone, Default)]
pub struct ListFilter {
    /// Empty means "any status".
    pub status: Vec<Status>,
    pub service: Option<String>,
    pub source: Option<Source>,
    /// Include archived tickets too. Default `false`.
    pub archived: bool,
    /// Only tickets written after this instant, in milliseconds.
    pub updated_since_ms: Option<i64>,
}

impl TicketStore {
    /// Opens the store of `vault_root` on the database bound to it: the daemon's (see
    /// [`aidp_state::bind_vault`]) or else `<state dir>/state.db`. Imports a legacy `TODO/` tree
    /// once, then loads the config files.
    pub fn open(vault_root: &Path) -> anyhow::Result<TicketStore> {
        let state = state_access::ready(vault_root)?;
        Ok(Self::assemble(vault_root, state))
    }

    /// Opens the store of `vault_root` on an explicit database.
    pub fn open_with(vault_root: &Path, database: Arc<StateDb>) -> anyhow::Result<TicketStore> {
        let state = state_access::prepare(
            vault_root,
            &aidp_state::vault_binding::normalize(vault_root),
            database,
        )?;
        Ok(Self::assemble(vault_root, state))
    }

    fn assemble(vault_root: &Path, state: state_access::VaultState) -> TicketStore {
        let (config, routing) = match &state.config_dir {
            Some(dir) => load_configs(dir),
            None => (Config::default(), Routing::default()),
        };
        TicketStore {
            vault_root: vault_root.to_path_buf(),
            database: state.database,
            config_dir: state.config_dir,
            config,
            routing,
        }
    }

    /// The vault root this store was opened with.
    pub fn vault_root(&self) -> &Path {
        &self.vault_root
    }

    /// The database the store reads and writes.
    pub fn database(&self) -> &Arc<StateDb> {
        &self.database
    }

    /// Directory of the hand-edited `config.yaml` and `routing.yaml`: the state directory.
    pub fn config_dir(&self) -> Option<&Path> {
        self.config_dir.as_deref()
    }

    /// `config.yaml`, as loaded at [`TicketStore::open`] time.
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// `routing.yaml`'s `repos:` table, as loaded at [`TicketStore::open`] time.
    pub fn routing(&self) -> &Routing {
        &self.routing
    }

    /// Tickets matching `filter`, in dequeue order ([`crate::order::sort_key`]).
    pub fn list(&self, filter: &ListFilter) -> Result<Vec<Ticket>, TicketError> {
        self.query(filter, false)
    }

    /// The sub-tasks of `key`, archived ones left out; only the rows naming it are decoded.
    pub fn children_of(&self, key: &str) -> Result<Vec<TicketChild>, TicketError> {
        let candidates = self
            .database
            .read(|connection| ticket_rows::child_candidates(connection, key))
            .map_err(read_failed("listing sub-tasks"))?;
        Ok(crate::links::children_of(key, &candidates))
    }

    /// [`Self::list`] without the finished tickets: status `done` or `cancelled`, or the done
    /// state label.
    pub fn list_live(&self, filter: &ListFilter) -> Result<Vec<Ticket>, TicketError> {
        let done_label = StateLabel::Done.label(&self.config.github.label_prefix);
        let mut tickets = self.query(filter, true)?;
        tickets.retain(|ticket| !ticket.labels.contains(&done_label));
        Ok(tickets)
    }

    fn query(&self, filter: &ListFilter, live: bool) -> Result<Vec<Ticket>, TicketError> {
        self.database
            .read(|connection| ticket_rows::query(connection, filter, live))
            .map_err(read_failed("listing tickets"))
    }

    /// One ticket by key (a primary-key lookup, archived included): the ticket, its body and the
    /// frontmatter keys `Ticket` has no field for. An unsafe key is refused with the rule it broke.
    pub fn get(&self, key: &str) -> anyhow::Result<(Ticket, String, serde_yaml::Mapping)> {
        safe_name::check("key", key)?;
        self.database
            .read(|connection| ticket_rows::fetch(connection, key))?
            .ok_or_else(|| {
                aidp_core::DomainError::NotFound(
                    crate::models::constants::messages::ticket_not_found(key),
                )
                .into()
            })
    }

    /// True when the detail (body, extra keys, journal) of ticket `key` was purged.
    pub fn detail_purged(&self, key: &str) -> Result<bool, TicketError> {
        self.database
            .read(|connection| {
                Ok(connection
                    .query_row(SELECT_TICKET_PURGED, [key], |row| row.get::<_, i64>(0))
                    .optional()?
                    .is_some_and(|purged| purged != 0))
            })
            .map_err(read_failed(format!("reading the purge mark of {key}")))
    }

    /// The ticket of `key` rendered as a note (frontmatter and body), for text and route retrieval.
    /// Only a ticket of `service` is returned.
    pub fn note_text(&self, key: &str, service: &str) -> Option<String> {
        let (ticket, body, extra) = self.get(key).ok()?;
        (ticket.service == service).then(|| crate::note::render(&ticket, &body, &extra))
    }

    /// The latest write time, in milliseconds, among the mirrors of `source` written after
    /// `since_ms`; `None` when none was. One indexed aggregate, no row is loaded.
    pub fn latest_update_since(
        &self,
        source: Source,
        since_ms: i64,
    ) -> Result<Option<i64>, TicketError> {
        self.database
            .read(|connection| {
                Ok(connection.query_row(
                    SELECT_LATEST_UPDATE,
                    rusqlite::params![source.as_str(), since_ms],
                    |row| row.get::<_, Option<i64>>(0),
                )?)
            })
            .map_err(read_failed("reading the latest ticket update"))
    }

    /// Keys of the live (not archived) bug tickets, from one indexed query.
    pub fn bug_keys(&self) -> Result<std::collections::HashSet<String>, TicketError> {
        self.database
            .read(|connection| {
                let mut statement = connection.prepare_cached(SELECT_BUG_KEYS)?;
                let keys = statement
                    .query_map([], |row| row.get::<_, String>(0))?
                    .collect::<Result<_, _>>()?;
                Ok(keys)
            })
            .map_err(read_failed("listing bug tickets"))
    }

    /// The status of each of `keys` that exists (archived included); unknown keys are absent.
    pub fn statuses_of(&self, keys: &[String]) -> Result<HashMap<String, Status>, TicketError> {
        let mut statuses = HashMap::new();
        for chunk in keys.chunks(STATUS_CHUNK) {
            let marks = vec!["?"; chunk.len()].join(", ");
            let sql = format!("SELECT key, status FROM tickets WHERE key IN ({marks})");
            let found = self.database.read(|connection| {
                let mut statement = connection.prepare_cached(&sql)?;
                let rows = statement
                    .query_map(rusqlite::params_from_iter(chunk.iter()), |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                    })?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            });
            for (key, status) in found.map_err(read_failed("reading ticket statuses"))? {
                if let Ok(status) = status.parse() {
                    statuses.insert(key, status);
                }
            }
        }
        Ok(statuses)
    }

    /// The live ticket of `service` (case-insensitive) whose recorded PR has this number.
    pub fn find_by_pr(&self, service: &str, number: u64) -> Result<Option<Ticket>, TicketError> {
        self.database
            .read(|connection| {
                let data: Option<String> = connection
                    .query_row(
                        SELECT_BY_PR,
                        rusqlite::params![number as i64, service],
                        |row| row.get(0),
                    )
                    .optional()?;
                Ok(data.map(|text| serde_json::from_str(&text)).transpose()?)
            })
            .map_err(read_failed(format!("looking up PR #{number} of {service}")))
    }

    /// Every ticket key, archived included. Only for callers that truly need all of them.
    pub fn all_keys(&self) -> Result<Vec<String>, TicketError> {
        self.database
            .read(|connection| {
                let mut statement = connection.prepare_cached(SELECT_ALL_KEYS)?;
                let keys = statement
                    .query_map([], |row| row.get::<_, String>(0))?
                    .collect::<Result<_, _>>()?;
                Ok(keys)
            })
            .map_err(read_failed("listing ticket keys"))
    }

    /// True when a ticket with this key exists, archived or not.
    pub fn contains(&self, key: &str) -> bool {
        safe_name::check("key", key).is_ok()
            && self
                .database
                .read(|connection| {
                    Ok(connection
                        .query_row(crate::models::constants::sql::TICKET_EXISTS, [key], |_| {
                            Ok(())
                        })
                        .is_ok())
                })
                .unwrap_or(false)
    }

    /// Reads `key` and applies `apply` to it inside one IMMEDIATE transaction, so concurrent
    /// editors (daemon, CLI processes) never overwrite each other's change. Nothing is written when
    /// `apply` changed nothing. `apply` must not
    /// use this store or its database; an `Err` from it rolls the write back.
    pub fn update<R>(
        &self,
        key: &str,
        apply: impl FnOnce(&mut Ticket, &mut String, &mut serde_yaml::Mapping) -> anyhow::Result<R>,
    ) -> anyhow::Result<R> {
        self.update_with(key, apply).map(|(_, result)| result)
    }

    /// [`Self::update`], also returning the ticket as it stands after `apply`.
    pub fn update_with<R>(
        &self,
        key: &str,
        apply: impl FnOnce(&mut Ticket, &mut String, &mut serde_yaml::Mapping) -> anyhow::Result<R>,
    ) -> anyhow::Result<(Ticket, R)> {
        self.update_in_transaction(key, |_, ticket, body, extra| apply(ticket, body, extra))
    }

    /// [`Self::update_with`], also handing `apply` the transaction's connection to read the
    /// other tickets from, so a check and its write see the same state.
    pub(crate) fn update_in_transaction<R>(
        &self,
        key: &str,
        apply: impl FnOnce(
            &rusqlite::Connection,
            &mut Ticket,
            &mut String,
            &mut serde_yaml::Mapping,
        ) -> anyhow::Result<R>,
    ) -> anyhow::Result<(Ticket, R)> {
        safe_name::check("key", key)?;
        self.database.write(|transaction| {
            let (mut ticket, mut body, mut extra) = ticket_rows::fetch(transaction, key)?
                .ok_or_else(|| {
                    aidp_core::DomainError::NotFound(
                        crate::models::constants::messages::ticket_not_found(key),
                    )
                })?;
            let before = (ticket.clone(), body.clone(), extra.clone());
            let result = apply(transaction, &mut ticket, &mut body, &mut extra)?;
            if before.0 == ticket && before.1 == body && before.2 == extra {
                return Ok((ticket, result));
            }
            safe_name::check("key", &ticket.key)?;
            safe_name::check("service", &ticket.service)?;
            ticket.recompute_derived();
            ticket.updated = chrono::Utc::now();
            ticket_rows::write(transaction, &ticket, &body, &extra, false)?;
            Ok((ticket, result))
        })
    }

    /// Recomputes derived fields, bumps `updated` and upserts the ticket in one transaction.
    /// Last writer wins: use it to create a ticket, [`Self::update`] to change one.
    ///
    /// `ticket.key` and `ticket.service` are validated with [`safe_name::check`] first.
    pub fn save(
        &self,
        ticket: &mut Ticket,
        body: &str,
        extra: &serde_yaml::Mapping,
    ) -> anyhow::Result<()> {
        safe_name::check("key", &ticket.key)?;
        safe_name::check("service", &ticket.service)?;
        ticket.recompute_derived();
        ticket.updated = chrono::Utc::now();
        self.database
            .write(|transaction| ticket_rows::write(transaction, ticket, body, extra, false))
    }

    /// Writes a ticket exactly as given, `updated` and derived fields included, archived or not.
    /// For imports and for tests that need a ticket last touched long ago.
    pub fn restore(
        &self,
        ticket: &Ticket,
        body: &str,
        extra: &serde_yaml::Mapping,
        archived: bool,
    ) -> anyhow::Result<()> {
        safe_name::check("key", &ticket.key)?;
        safe_name::check("service", &ticket.service)?;
        self.database.write(|transaction| {
            ticket_rows::write(transaction, ticket, body, extra, archived)?;
            if archived {
                transaction.execute(MARK_ARCHIVED, [&ticket.key])?;
            }
            Ok(())
        })
    }

    /// `<prefix>-<n>` with `prefix = config.local.key_prefix` and `n` one above both the counter
    /// and the highest number ever used under that prefix. One transaction, so a daemon and a CLI
    /// process never allocate the same key.
    pub fn allocate_key(&self) -> anyhow::Result<String> {
        let prefix = self.config.local.key_prefix.clone();
        self.database.write(|transaction| {
            let stored: u64 = meta_get(transaction, META_COUNTER)?
                .and_then(|text| text.trim().parse().ok())
                .unwrap_or(0);
            let existing: i64 =
                transaction.query_row(MAX_KEY_NUMBER, [&prefix], |row| row.get(0))?;
            let next = stored.max(existing.max(0) as u64) + 1;
            meta_set(transaction, META_COUNTER, &next.to_string())?;
            Ok(format!("{prefix}-{next}"))
        })
    }

    /// Writes a new local `todo` ticket and journals its creation by `actor`; returns its key.
    /// The service is checked by the caller.
    pub fn create_local(&self, draft: LocalTicket, actor: Actor) -> anyhow::Result<String> {
        let key = self.allocate_key()?;
        let template = draft.template.or_else(|| {
            self.routing()
                .template_for(&draft.service)
                .map(str::to_string)
        });
        let raw_body = draft
            .body
            .unwrap_or_else(|| note::default_body(&key, &draft.summary));
        let mut ticket = Ticket {
            r#type: draft.issue_type,
            priority: draft.priority,
            template,
            track: draft.track,
            labels: draft.labels,
            epic: draft.epic,
            ..Ticket::new(
                key.clone(),
                Source::Local,
                draft.summary,
                draft.service,
                chrono::Utc::now(),
            )
        };
        self.save(
            &mut ticket,
            &note::normalise_body(&raw_body),
            &serde_yaml::Mapping::new(),
        )?;
        ledger::append(
            self.vault_root(),
            &Event::new(key.clone(), None, Status::Todo, actor),
        );
        Ok(key)
    }

    /// Moves a ticket to another service: updates `service` and the derived tags.
    ///
    /// `service`'s shape is validated with [`safe_name::check`]; `key` by [`Self::get`].
    pub fn move_to_service(&self, key: &str, service: &str) -> anyhow::Result<()> {
        safe_name::check("service", service)?;
        self.update(key, |ticket, _, _| {
            ticket.service = service.to_string();
            ticket.autopilot.routed_by_hand = service != UNROUTED_SERVICE;
            Ok(())
        })
    }

    /// Archives every `done`/`cancelled` ticket older than `config.local.archive_after_days`
    /// with one UPDATE-per-row transaction over an indexed query.
    pub fn archive_sweep(&self) -> anyhow::Result<usize> {
        let cutoff = self.archive_cutoff().timestamp_millis();
        self.database.write(|transaction| {
            let keys: Vec<String> = {
                let mut statement = transaction.prepare_cached(SELECT_ARCHIVABLE)?;
                let keys = statement
                    .query_map([cutoff], |row| row.get::<_, String>(0))?
                    .collect::<Result<_, _>>()?;
                keys
            };
            let mut archived = 0usize;
            for key in keys {
                archived += transaction.execute(MARK_ARCHIVED, [&key])?;
            }
            Ok(archived)
        })
    }

    fn archive_cutoff(&self) -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now() - chrono::Duration::days(self.config.local.archive_after_days as i64)
    }

    /// The immediate child directory names of `Pipelines/` and `Knowledge/`
    /// in `vault_root` — the pivot that ties a ticket's `service` to a real
    /// project (vision §5: "le nom du service est le pivot... identique au
    /// dossier `Pipelines/<repo>/` du vault").
    pub fn known_services(vault_root: &Path) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for top in [PIPELINES_DIR, KNOWLEDGE_DIR] {
            let Ok(entries) = fs::read_dir(vault_root.join(top)) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_dir() {
                    continue;
                }
                let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                    continue;
                };
                if name.starts_with('_') || name.starts_with('.') {
                    continue;
                }
                out.insert(name.to_string());
            }
        }
        out
    }

    /// Refuse a `service` that is either a reserved name — `unrouted`,
    /// `archive`, `.state`, anything starting with `_` or `.`, or anything
    /// containing a path separator — or, absent `allow_unknown`, one that
    /// matches no `Pipelines/<service>` nor `Knowledge/<service>` folder in
    /// the vault. Reserved names are refused **even with** `allow_unknown`:
    /// `unrouted/` is a sink for unroutable Jira mirrors, never a service.
    ///
    /// The shape half of this (starts with `_`/`.`, contains a separator,
    /// contains `:`, control characters, anything `safe_name::check` catches
    /// via the `Path` component invariant) is delegated to
    /// [`safe_name::check`] — this function still raises the same "reserved
    /// name" message for a shape violation as it always has, so its error
    /// text (and the two tests that pin it) do not change.
    pub fn check_service(
        vault_root: &Path,
        service: &str,
        allow_unknown: bool,
    ) -> anyhow::Result<()> {
        if safe_name::check("service", service).is_err()
            || RESERVED_SERVICE_NAMES.contains(&service)
        {
            anyhow::bail!(
                "`{service}` is a reserved name and can never be a service (reserved: {}; also refused: `_`- or `.`-prefixed names and path separators)",
                RESERVED_SERVICE_NAMES.join(", ")
            );
        }
        if allow_unknown {
            return Ok(());
        }
        let known = Self::known_services(vault_root);
        if known.contains(service) {
            return Ok(());
        }
        let listed = if known.is_empty() {
            "none".to_string()
        } else {
            known.into_iter().collect::<Vec<_>>().join(", ")
        };
        anyhow::bail!(
            "unknown service `{service}`: no `Pipelines/{service}` or `Knowledge/{service}` folder in the vault (known services: {listed}); pass --allow-unknown-service to bypass"
        );
    }
}

/// How many times each config directory was parsed, for the tests proving the cache holds.
#[cfg(test)]
pub(crate) static CONFIG_PARSES: std::sync::LazyLock<Mutex<HashMap<PathBuf, usize>>> =
    std::sync::LazyLock::new(Mutex::default);

pub(crate) type Stamp = Option<(SystemTime, u64)>;
type ConfigCache = HashMap<PathBuf, ((Stamp, Stamp), Config, Routing)>;

/// Parsed `config.yaml` and `routing.yaml` by directory, with the stamps they were read at.
static CONFIG_CACHE: OnceLock<Mutex<ConfigCache>> = OnceLock::new();

pub(crate) fn stamp_of(path: &Path) -> Stamp {
    fs::metadata(path)
        .ok()
        .and_then(|meta| Some((meta.modified().ok()?, meta.len())))
}

/// `config.yaml` of `dir`, re-read only when its stamp changed.
pub(crate) fn cached_config(dir: &Path) -> Config {
    load_configs(dir).0
}

fn load_configs(dir: &Path) -> (Config, Routing) {
    let stamps = (
        stamp_of(&dir.join(CONFIG_YAML_FILE)),
        stamp_of(&dir.join(ROUTING_FILE)),
    );
    let mut cache = lock(CONFIG_CACHE.get_or_init(Mutex::default));
    if let Some((known, config, routing)) = cache.get(dir) {
        if *known == stamps {
            return (config.clone(), routing.clone());
        }
    }
    #[cfg(test)]
    {
        *lock(&CONFIG_PARSES).entry(dir.to_path_buf()).or_default() += 1;
    }
    let config = config::load_dir(dir);
    let routing = config::load_routing_dir(dir);
    cache.insert(dir.to_path_buf(), (stamps, config.clone(), routing.clone()));
    (config, routing)
}

#[cfg(test)]
#[path = "../tests/unit/live_listing_tests.rs"]
mod live_listing_tests;

#[cfg(test)]
#[path = "../tests/unit/store_tests.rs"]
mod store_tests;

#[cfg(test)]
#[path = "../tests/unit/ticket_storage_tests.rs"]
mod ticket_storage_tests;

#[cfg(test)]
#[path = "../tests/unit/ticket_plan_tests.rs"]
mod ticket_plan_tests;

#[cfg(test)]
#[path = "../tests/unit/ticket_purge_tests.rs"]
mod ticket_purge_tests;
