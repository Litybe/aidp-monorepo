//! Finds what the archive may move: legacy state files that the database now holds, and the notes
//! the old generators wrote. Anything not provably legacy stays.

use super::notes;
use crate::models::constants::flow_sql::{
    FLOW_DIR, LEGACY_INDEX_DIR, LEGACY_INDEX_FILE, LEGACY_JOURNAL_FILE, LEGACY_RUNTIME_FILE,
    LEGACY_STATE_FILE, PIPELINES_DIR,
};
use crate::models::constants::legacy_archive::*;
use crate::models::constants::session_sql::SESSION_EXISTS;
use crate::models::enums::ArchiveCategory;
use crate::models::{LegacyArchiveEntry, LegacyArchiveIssue, LegacyArchivePlan};
use aidp_core::models::constants::run_sql::{
    IMPORT_MAX_DEPTH, LEGACY_NATIVE_RUN_FILE, LEGACY_RUN_STATE_FILE, RUN_EXISTS,
};
use aidp_core::vault::NOTE_PREFIX;
use aidp_memory::models::constants::paths::MEMORY_DIR;
use aidp_state::StateDb;
use aidp_tickets::models::constants::state_keys::{
    LEGACY_DISPATCHER_FILE, LEGACY_EVENTS_FILE, LEGACY_STATE_DIR, LEGACY_TODO_DIR,
    META_IMPORT_REPORT,
};
use rusqlite::OptionalExtension;
use std::fs;
use std::path::{Path, PathBuf};

const FLOW_EXISTS: &str = "SELECT COUNT(*) FROM flows WHERE key = ?1";
const NOT_IN_DATABASE: &str = "not in the database";

enum FlowStateFile {
    Flow(String),
    Document,
    Unreadable,
}

/// Scans the vault and the state directory against what `database` holds.
pub fn scan(vault_root: &Path, state_dir: &Path, database: &StateDb) -> LegacyArchivePlan {
    let mut scanner = Scanner {
        vault_root,
        state_dir,
        database,
        plan: LegacyArchivePlan::default(),
    };
    scanner.todo();
    scanner.walk(&vault_root.join(PIPELINES_DIR), 0, false);
    scanner.state_files();
    scanner.plan
}

struct Scanner<'a> {
    vault_root: &'a Path,
    state_dir: &'a Path,
    database: &'a StateDb,
    plan: LegacyArchivePlan,
}

struct Listing {
    files: Vec<(String, PathBuf)>,
    dirs: Vec<PathBuf>,
}

fn list(dir: &Path) -> Listing {
    let mut listing = Listing {
        files: Vec::new(),
        dirs: Vec::new(),
    };
    let Ok(entries) = fs::read_dir(dir) else {
        return listing;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        if kind.is_file() {
            listing.files.push((name, entry.path()));
        } else if kind.is_dir() && !name.starts_with('.') {
            listing.dirs.push(entry.path());
        }
    }
    listing.files.sort();
    listing.dirs.sort();
    listing
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn tree_size(path: &Path) -> (u64, usize) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return (0, 0);
    };
    if !metadata.is_dir() {
        return (metadata.len(), 1);
    }
    let mut total = (0, 0);
    for entry in fs::read_dir(path).into_iter().flatten().flatten() {
        let (size, files) = tree_size(&entry.path());
        total = (total.0 + size, total.1 + files);
    }
    total
}

fn relative_text(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|part| part.as_os_str().to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/")
}

impl Scanner<'_> {
    fn add(&mut self, category: ArchiveCategory, root: &Path, path: &Path) {
        let (size, files) = tree_size(path);
        self.plan.entries.push(LegacyArchiveEntry {
            category,
            source: path.to_path_buf(),
            relative: relative_text(root, path),
            size,
            files,
            is_dir: path.is_dir(),
            destination: None,
            moved: Vec::new(),
            remaining: Vec::new(),
        });
    }

    fn fail(&mut self, category: ArchiveCategory, path: &Path, reason: &str) {
        self.plan.failures.push(LegacyArchiveIssue {
            category,
            path: path.display().to_string(),
            reason: reason.to_string(),
        });
    }

    fn keep(&mut self, category: ArchiveCategory, path: &Path, reason: &str) {
        self.plan.kept.push(LegacyArchiveIssue {
            category,
            path: path.display().to_string(),
            reason: reason.to_string(),
        });
    }

    fn exists(&self, sql: &str, key: &str) -> bool {
        self.database
            .read(|connection| {
                Ok(connection
                    .query_row(sql, [key], |row| row.get::<_, i64>(0))
                    .optional()?
                    .unwrap_or(0)
                    > 0)
            })
            .unwrap_or(false)
    }

    fn todo(&mut self) {
        let todo = self.vault_root.join(LEGACY_TODO_DIR);
        if !todo.is_dir() {
            return;
        }
        let skipped = self
            .database
            .read(|connection| Ok(aidp_state::meta::meta_get(connection, META_IMPORT_REPORT)?))
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|report| report["bad_events"].as_u64())
            .unwrap_or(0);
        if skipped > 0 {
            let journal = todo.join(LEGACY_STATE_DIR).join(LEGACY_EVENTS_FILE);
            self.fail(
                ArchiveCategory::Todo,
                &journal,
                &format!(
                    "{skipped} journal line(s) could not be parsed and are not in the database"
                ),
            );
        }
        for path in aidp_tickets::note_sync::unimported_files(&todo) {
            self.plan.listed.push(LegacyArchiveIssue {
                category: ArchiveCategory::Todo,
                path: path.display().to_string(),
                reason: "not read by any importer (nothing of it is in the database); it is moved with its folder".to_string(),
            });
        }
        self.add(ArchiveCategory::Todo, self.vault_root, &todo);
    }

    fn walk(&mut self, dir: &Path, depth: usize, inside_run: bool) {
        let listing = list(dir);
        let has_run_state = listing
            .files
            .iter()
            .any(|(name, _)| name == LEGACY_RUN_STATE_FILE);
        let is_run_dir = !inside_run && depth <= IMPORT_MAX_DEPTH && has_run_state;
        let parent_name = name_of(dir);
        if is_run_dir {
            self.run_files(&listing);
        }
        if depth == RUN_DEPTH && parent_name == FLOW_DIR {
            self.flow_files(&listing);
        }
        for (name, path) in &listing.files {
            if name.starts_with(NOTE_PREFIX) && name.ends_with(NOTE_SUFFIX) {
                self.note(name, path, &parent_name, depth);
            } else if name == LEGACY_NATIVE_RUN_FILE && !is_run_dir && !inside_run {
                match listing
                    .files
                    .iter()
                    .find(|(sibling, _)| sibling == LEGACY_RUN_STATE_FILE)
                {
                    Some((_, state_path)) => {
                        self.keep(
                            ArchiveCategory::Runs,
                            state_path,
                            BEYOND_IMPORT_DEPTH_REASON,
                        );
                        self.keep(ArchiveCategory::Runs, path, BEYOND_IMPORT_DEPTH_REASON);
                    }
                    None => self.keep(ArchiveCategory::Runs, path, NATIVE_WITHOUT_STATE_REASON),
                }
            }
        }
        if depth >= SCAN_MAX_DEPTH {
            return;
        }
        for child in &listing.dirs {
            self.walk(child, depth + 1, inside_run || is_run_dir);
        }
    }

    fn run_files(&mut self, listing: &Listing) {
        for (name, path) in &listing.files {
            if name != LEGACY_RUN_STATE_FILE && name != LEGACY_NATIVE_RUN_FILE {
                continue;
            }
            if name == LEGACY_RUN_STATE_FILE {
                match json_text_field(path, "run_id") {
                    None => self.fail(ArchiveCategory::Runs, path, "unreadable run state"),
                    Some(run_id) if !self.exists(RUN_EXISTS, &run_id) => {
                        self.fail(ArchiveCategory::Runs, path, NOT_IN_DATABASE)
                    }
                    Some(_) => {}
                }
            }
            self.add(ArchiveCategory::Runs, self.vault_root, path);
        }
    }

    fn flow_files(&mut self, listing: &Listing) {
        let Some((_, state)) = listing
            .files
            .iter()
            .find(|(name, _)| name == LEGACY_STATE_FILE)
        else {
            for (name, path) in &listing.files {
                if name == LEGACY_RUNTIME_FILE || name == LEGACY_JOURNAL_FILE {
                    self.keep(ArchiveCategory::Flows, path, "no state.json beside it");
                }
            }
            return;
        };
        match flow_state_key(state) {
            FlowStateFile::Document => {
                self.keep(
                    ArchiveCategory::Flows,
                    state,
                    "not a flow state: left in place as a document",
                );
                return;
            }
            FlowStateFile::Unreadable => {
                self.fail(ArchiveCategory::Flows, state, "unreadable flow state")
            }
            FlowStateFile::Flow(key) if !self.exists(FLOW_EXISTS, &key) => {
                self.fail(ArchiveCategory::Flows, state, NOT_IN_DATABASE)
            }
            FlowStateFile::Flow(_) => {}
        }
        for (name, path) in &listing.files {
            if [LEGACY_STATE_FILE, LEGACY_RUNTIME_FILE, LEGACY_JOURNAL_FILE]
                .contains(&name.as_str())
            {
                self.add(ArchiveCategory::Flows, self.vault_root, path);
            }
        }
    }

    fn note(&mut self, name: &str, path: &Path, parent_name: &str, depth: usize) {
        let expected_slot = name == DASHBOARD_NOTE
            || name == FLOW_NOTE
            || name == format!("{NOTE_PREFIX}{parent_name}{NOTE_SUFFIX}");
        if !expected_slot {
            return;
        }
        let small = fs::metadata(path).is_ok_and(|meta| meta.len() <= NOTE_MAX_BYTES);
        let text = small
            .then(|| aidp_util::text::read_text_file(path).ok())
            .flatten();
        match text.and_then(|text| notes::recognise(name, parent_name, depth, &text)) {
            Some(_) => self.add(ArchiveCategory::GeneratedNotes, self.vault_root, path),
            None => self.keep(
                ArchiveCategory::GeneratedNotes,
                path,
                "named like a generated note but carries no complete generator marker",
            ),
        }
    }

    fn state_files(&mut self) {
        let sessions = self.state_dir.join(SESSIONS_DIR);
        for (name, path) in list(&sessions).files {
            let Some(id) = name.strip_suffix(SESSION_RECORD_SUFFIX) else {
                continue;
            };
            if !self.exists(SESSION_EXISTS, id) {
                self.fail(ArchiveCategory::Sessions, &path, NOT_IN_DATABASE);
            }
            self.add(ArchiveCategory::Sessions, self.state_dir, &path);
        }
        for index in [
            self.state_dir
                .join(LEGACY_INDEX_DIR)
                .join(LEGACY_INDEX_FILE),
            self.state_dir
                .join(NATIVE_RUNS_DIR)
                .join(NATIVE_RUNS_INDEX_FILE),
        ] {
            if index.is_file() {
                self.add(ArchiveCategory::Indexes, self.state_dir, &index);
            }
        }
        for (name, path) in list(&self.state_dir.join(MEMORY_DIR)).files {
            if name.starts_with(VAULT_INDEX_PREFIX) {
                self.add(ArchiveCategory::Indexes, self.state_dir, &path);
            }
        }
        let dispatcher = self.state_dir.join(LEGACY_DISPATCHER_FILE);
        if dispatcher.is_file() {
            self.add(ArchiveCategory::Dispatcher, self.state_dir, &dispatcher);
        }
    }
}

fn json_text_field(path: &Path, field: &str) -> Option<String> {
    let text = aidp_util::text::read_text_file(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value.get(field)?.as_str().map(str::to_string)
}

fn flow_state_key(path: &Path) -> FlowStateFile {
    let Some(text) = aidp_util::text::read_text_file(path).ok() else {
        return FlowStateFile::Unreadable;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return FlowStateFile::Unreadable;
    };
    let Some(object) = value.as_object() else {
        return FlowStateFile::Document;
    };
    if !object.contains_key("def") {
        return FlowStateFile::Document;
    }
    match serde_json::from_value::<aidp_flows::FlowState>(value) {
        Ok(state) => FlowStateFile::Flow(state.key),
        Err(_) => FlowStateFile::Unreadable,
    }
}
