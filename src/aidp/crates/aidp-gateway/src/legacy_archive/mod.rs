//! `aidp vault archive-legacy`: moves the legacy state files the database replaced out of the
//! vault and the state directory, after making sure their importers ran. Never deletes.

mod imports;
pub use imports::{ensure_imported, import_all};
mod mover;
mod notes;
mod scan;

use crate::models::constants::legacy_archive::*;
use crate::models::enums::ArchiveCategory;
use crate::models::{
    LegacyArchiveEntry, LegacyArchiveIssue, LegacyArchiveOptions, LegacyArchiveReport,
    LegacyArchiveTotal,
};
use anyhow::Context;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Plans the archive and, with `options.apply`, performs it and writes its manifest.
pub fn run(options: &LegacyArchiveOptions) -> anyhow::Result<LegacyArchiveReport> {
    let _daemon_free = options
        .apply
        .then(|| crate::daemon_lock::DaemonLock::exclusive_with(&options.state_dir, options.force))
        .transpose()?;
    let (database, import_failures) =
        imports::ensure_imported(&options.vault_root, &options.state_dir, options.apply)?;
    let mut plan = scan::scan(&options.vault_root, &options.state_dir, &database);
    let mut failures = import_failures;
    failures.append(&mut plan.failures);
    let mut seen = BTreeSet::new();
    failures.retain(|failure| seen.insert((failure.category, failure.path.clone())));
    let blocked_categories: BTreeSet<ArchiveCategory> =
        failures.iter().map(|failure| failure.category).collect();
    let mut entries: Vec<LegacyArchiveEntry> = plan
        .entries
        .into_iter()
        .filter(|entry| options.force || !blocked_categories.contains(&entry.category))
        .collect();
    entries.sort_by(|left, right| {
        (left.category, &left.relative).cmp(&(right.category, &right.relative))
    });
    let mut report = LegacyArchiveReport {
        applied: false,
        complete: false,
        force: options.force,
        vault_root: options.vault_root.clone(),
        state_dir: options.state_dir.clone(),
        created_at: aidp_util::time::iso_millis(chrono::Utc::now()),
        archive_dir: None,
        totals: totals_of(&entries),
        total_size: entries.iter().map(|entry| entry.size).sum(),
        entries,
        kept: plan.kept,
        blocked: failures,
        errors: Vec::new(),
        listed: plan.listed,
    };
    if options.apply && !report.entries.is_empty() {
        apply(&mut report)?;
    }
    Ok(report)
}

fn totals_of(entries: &[LegacyArchiveEntry]) -> Vec<LegacyArchiveTotal> {
    ArchiveCategory::ALL
        .iter()
        .filter_map(|category| {
            let group: Vec<&LegacyArchiveEntry> = entries
                .iter()
                .filter(|entry| entry.category == *category)
                .collect();
            (!group.is_empty()).then(|| LegacyArchiveTotal {
                category: *category,
                entries: group.len(),
                files: group.iter().map(|entry| entry.files).sum(),
                size: group.iter().map(|entry| entry.size).sum(),
            })
        })
        .collect()
}

fn fresh_archive_dir(state_dir: &Path) -> PathBuf {
    let stamp = chrono::Utc::now().format(TIMESTAMP_FORMAT).to_string();
    let base = state_dir.join(ARCHIVE_DIR);
    let mut candidate = base.join(&stamp);
    let mut attempt = 1;
    while candidate.exists() {
        attempt += 1;
        candidate = base.join(format!("{stamp}-{attempt}"));
    }
    candidate
}

/// The incomplete archive folder (an interrupted or failed apply left it) whose manifest is the
/// latest, by the instant the manifest records and not by the folder name; its manifest too.
fn incomplete_archive(state_dir: &Path) -> Option<(PathBuf, LegacyArchiveReport)> {
    let folders: Vec<PathBuf> = std::fs::read_dir(state_dir.join(ARCHIVE_DIR))
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();
    folders
        .into_iter()
        .filter_map(|folder| {
            let text = std::fs::read_to_string(folder.join(MANIFEST_FILE)).ok()?;
            let manifest: LegacyArchiveReport = serde_json::from_str(&text).ok()?;
            let at = chrono::DateTime::parse_from_rfc3339(&manifest.created_at).ok();
            (!manifest.complete).then_some((at, folder, manifest))
        })
        .max_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)))
        .map(|(_, folder, manifest)| (folder, manifest))
}

/// Keeps the manifest of an earlier, incomplete apply next to the one about to replace it.
fn keep_previous_manifest(archive_dir: &Path) -> anyhow::Result<()> {
    let current = archive_dir.join(MANIFEST_FILE);
    if !current.is_file() {
        return Ok(());
    }
    let mut number = 1;
    let mut kept = archive_dir.join(format!("{PREVIOUS_MANIFEST_PREFIX}{number}.json"));
    while kept.exists() {
        number += 1;
        kept = archive_dir.join(format!("{PREVIOUS_MANIFEST_PREFIX}{number}.json"));
    }
    std::fs::copy(&current, &kept)
        .with_context(|| format!("keeping the earlier manifest as {}", kept.display()))?;
    Ok(())
}

fn apply(report: &mut LegacyArchiveReport) -> anyhow::Result<()> {
    let (archive_dir, earlier) = match incomplete_archive(&report.state_dir) {
        Some((folder, manifest)) => {
            keep_previous_manifest(&folder)?;
            (folder, manifest.entries)
        }
        None => (fresh_archive_dir(&report.state_dir), Vec::new()),
    };
    let planned = report.entries.len();
    carry_over(&mut report.entries, earlier);
    std::fs::create_dir_all(&archive_dir)
        .with_context(|| format!("creating {}", archive_dir.display()))?;
    report.applied = true;
    report.complete = false;
    write_manifest(report, &archive_dir)?;
    for index in 0..planned {
        let entry = &report.entries[index];
        let destination = archive_dir.join(&entry.relative);
        let outcome = mover::move_tree(&entry.source, &destination, &mover::REAL_OPS);
        let entry = &mut report.entries[index];
        if !outcome.moved.is_empty() {
            entry.destination = Some(destination);
        }
        entry.moved.extend(outcome.moved);
        entry.remaining = outcome.remaining;
        if let Some(error) = outcome.error {
            report.errors.push(LegacyArchiveIssue {
                category: entry.category,
                path: entry.source.display().to_string(),
                reason: format!(
                    "{error} ({} file(s) moved, {} left in place)",
                    entry.moved.len(),
                    entry.remaining.len()
                ),
            });
        }
        write_manifest(report, &archive_dir)?;
    }
    report.complete = report.errors.is_empty();
    write_manifest(report, &archive_dir)?;
    report.archive_dir = Some(archive_dir);
    Ok(())
}

/// Folds the entries an earlier, interrupted apply moved into `entries`: an entry still planned
/// keeps what was already moved, one fully moved is appended. Returns how many were appended.
fn carry_over(entries: &mut Vec<LegacyArchiveEntry>, earlier: Vec<LegacyArchiveEntry>) -> usize {
    let mut appended = 0;
    for previous in earlier {
        if previous.moved.is_empty() {
            continue;
        }
        match entries.iter_mut().find(|entry| {
            entry.category == previous.category && entry.relative == previous.relative
        }) {
            Some(entry) => {
                entry.moved = previous.moved;
                entry.destination = previous.destination;
            }
            None => {
                entries.push(previous);
                appended += 1;
            }
        }
    }
    appended
}

fn write_manifest(report: &mut LegacyArchiveReport, archive_dir: &Path) -> anyhow::Result<()> {
    report.archive_dir = Some(archive_dir.to_path_buf());
    let manifest = serde_json::to_string_pretty(report)?;
    std::fs::write(archive_dir.join(MANIFEST_FILE), manifest)
        .with_context(|| format!("writing the manifest in {}", archive_dir.display()))
}

#[cfg(test)]
#[path = "../../tests/unit/legacy_archive_tests.rs"]
mod tests;
