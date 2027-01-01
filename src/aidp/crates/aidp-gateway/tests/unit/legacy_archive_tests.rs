use super::*;
use aidp_flows::{FlowDef, FlowState};
use aidp_testkit::temp_workspace::TempWorkspace;
use aidp_testkit::write_file::write_file;
use std::collections::BTreeSet;
use std::fs;

const TICKET_NOTE: &str = include_str!("../fixtures/legacy_archive/ticket.md");
const RUN_STATE: &str = include_str!("../fixtures/legacy_archive/run-state.json");
const SESSION: &str = include_str!("../fixtures/legacy_archive/session.json");
const STAGE_STATE: &str = include_str!("../fixtures/legacy_archive/stage-state.json");
const GENERATED: &str = include_str!("../fixtures/legacy_archive/generated_note.md");
const FLOW_NOTE_TEXT: &str = include_str!("../fixtures/legacy_archive/flow_note.md");
const KIND_PLACEHOLDER: &str = "KIND";
const FLOW_KEY: &str = "GH-1";

fn generated(kind: &str) -> String {
    GENERATED.replace(KIND_PLACEHOLDER, kind)
}

struct Tree {
    root: TempWorkspace,
}

impl Tree {
    fn vault(&self) -> PathBuf {
        self.root.child("vault")
    }

    fn state(&self) -> PathBuf {
        self.root.child("state")
    }

    fn options(&self, apply: bool) -> LegacyArchiveOptions {
        LegacyArchiveOptions {
            vault_root: self.vault(),
            state_dir: self.state(),
            apply,
            force: false,
        }
    }

    fn files(&self) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        for base in [self.vault(), self.state()] {
            collect(&base, &base, &mut found);
        }
        found
    }
}

fn collect(base: &Path, dir: &Path, found: &mut BTreeSet<String>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(base, &path, found);
        } else {
            found.insert(
                path.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

fn legacy_tree(name: &str) -> Tree {
    let tree = Tree {
        root: TempWorkspace::new(name),
    };
    let (vault, state) = (tree.vault(), tree.state());
    drop(aidp_state::db::StateDb::open_in(&state).unwrap());
    write_file(&vault, "TODO/PixelHood/GH-378.md", TICKET_NOTE);
    write_file(&vault, "TODO/.state/counter.json", "{\"last\": 400}");
    let pipelines = vault.join("Pipelines");
    write_file(&pipelines, "_Pipelines.md", generated("dashboard"));
    write_file(&pipelines, "game/_game.md", generated("repo"));
    let ticket = pipelines.join("game/GH-1");
    write_file(&ticket, "_GH-1.md", generated("feature"));
    write_file(&ticket, "_flow.md", FLOW_NOTE_TEXT);
    write_file(&ticket, "research.md", "# Research by a human\n");
    write_file(&ticket, "_ideas.md", "# Ideas\n");
    let flow_state = FlowState::new(FLOW_KEY, FlowDef::default());
    write_file(
        &ticket,
        "flow/state.json",
        serde_json::to_string(&flow_state).unwrap(),
    );
    write_file(&ticket, "flow/runtime.json", "{}");
    write_file(&ticket, "flow/journal.jsonl", "");
    write_file(&ticket, "flow/reports/1.md", "# Report\n");
    write_file(&ticket, "flow/inputs/answer.txt", "yes");
    let run = ticket.join("run-1");
    write_file(&run, "run-state.json", RUN_STATE);
    write_file(&run, "native-run.json", "{\"status\":\"done\"}");
    write_file(&run, "_run-1.md", generated("run"));
    write_file(&run, "workflow.js", "// script");
    write_file(&run, "dev/report.md", "# Dev report\n");
    write_file(&run, "dev/state.json", STAGE_STATE);
    write_file(&run, "dev/_dev.md", generated("stage"));
    let edited = format!("{}\nHand written addition.\n", generated("stage"));
    write_file(&run, "review/_review.md", &edited);
    write_file(
        &vault,
        "Knowledge/game/Features/_Features.md",
        generated("knowledge-features"),
    );
    write_file(&vault, "Knowledge/game/Login.md", "# Login\n");
    write_file(&state, "sessions/s1.json", SESSION);
    write_file(&state, "sessions/s1.events.jsonl", "{}\n");
    write_file(&state, "flows/index.json", "{}");
    write_file(&state, "native-runs/index.json", "{}");
    write_file(&state, "memory/vault-index.sqlite", "sqlite");
    write_file(&state, "memory/vault-index.sqlite-wal", "wal");
    write_file(&state, "dispatcher.json", "{\"paused\": true}");
    write_file(&state, "config.yaml", "slots: 1\n");
    tree
}

const MOVED: [&str; 19] = [
    "TODO/.state/counter.json",
    "TODO/PixelHood/GH-378.md",
    "Pipelines/game/GH-1/run-1/native-run.json",
    "Pipelines/game/GH-1/run-1/run-state.json",
    "Pipelines/game/GH-1/flow/journal.jsonl",
    "Pipelines/game/GH-1/flow/runtime.json",
    "Pipelines/game/GH-1/flow/state.json",
    "Pipelines/_Pipelines.md",
    "Pipelines/game/_game.md",
    "Pipelines/game/GH-1/_GH-1.md",
    "Pipelines/game/GH-1/_flow.md",
    "Pipelines/game/GH-1/run-1/_run-1.md",
    "Pipelines/game/GH-1/run-1/dev/_dev.md",
    "sessions/s1.json",
    "flows/index.json",
    "native-runs/index.json",
    "memory/vault-index.sqlite",
    "memory/vault-index.sqlite-wal",
    "dispatcher.json",
];

const STAYING: [&str; 13] = [
    "Pipelines/game/GH-1/research.md",
    "Pipelines/game/GH-1/_ideas.md",
    "Pipelines/game/GH-1/flow/reports/1.md",
    "Pipelines/game/GH-1/flow/inputs/answer.txt",
    "Pipelines/game/GH-1/run-1/workflow.js",
    "Pipelines/game/GH-1/run-1/dev/report.md",
    "Pipelines/game/GH-1/run-1/dev/state.json",
    "Pipelines/game/GH-1/run-1/review/_review.md",
    "Knowledge/game/Features/_Features.md",
    "Knowledge/game/Login.md",
    "sessions/s1.events.jsonl",
    "config.yaml",
    "state.db",
];

#[test]
fn a_dry_run_lists_everything_and_moves_nothing() {
    let tree = legacy_tree("archive-dry-run");
    let before = tree.files();
    let report = run(&tree.options(false)).unwrap();
    assert!(!report.applied);
    assert!(report.archive_dir.is_none());
    assert!(report.errors.is_empty() && report.blocked.is_empty());
    let planned: BTreeSet<String> = report
        .entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.relative.clone())
        .collect();
    let expected_files: BTreeSet<String> = MOVED
        .iter()
        .filter(|name| !name.starts_with("TODO/"))
        .map(|name| name.to_string())
        .collect();
    assert_eq!(planned, expected_files);
    let todo = report
        .entries
        .iter()
        .find(|entry| entry.category == ArchiveCategory::Todo)
        .unwrap();
    assert!(todo.is_dir && todo.files == 2);
    assert_eq!(tree.files().len(), before.len());
    assert!(before.is_subset(&tree.files()));
    assert!(!tree.state().join("legacy-archive").exists());
    let categories: Vec<ArchiveCategory> =
        report.totals.iter().map(|total| total.category).collect();
    assert_eq!(categories, ArchiveCategory::ALL.to_vec());
    assert!(report.total_size > 0);
    assert_eq!(report.kept.len(), 1);
    assert!(report.kept[0].path.ends_with("_review.md"));
}

#[test]
fn a_run_state_deeper_than_the_importer_depth_is_kept_with_the_true_reason() {
    let tree = legacy_tree("archive-deep-run-state");
    let evidence = tree
        .vault()
        .join("Pipelines/game/GH-1/doctor/probe/evidence");
    write_file(&evidence, "native-run.json", "{\"status\":\"done\"}");
    write_file(&evidence, "run-state.json", RUN_STATE);

    let report = run(&tree.options(false)).unwrap();

    let deep: Vec<&LegacyArchiveIssue> = report
        .kept
        .iter()
        .filter(|issue| issue.path.contains("evidence"))
        .collect();
    assert_eq!(deep.len(), 2, "{deep:?}");
    for issue in deep {
        assert_eq!(issue.reason, BEYOND_IMPORT_DEPTH_REASON);
        assert_eq!(issue.category, ArchiveCategory::Runs);
    }
    assert!(report
        .kept
        .iter()
        .all(|issue| !issue.reason.contains("without a run-state.json")));
}

#[test]
fn a_native_run_without_any_run_state_keeps_its_own_reason() {
    let tree = legacy_tree("archive-lonely-native");
    let lonely = tree.vault().join("Pipelines/game/GH-1/lonely");
    write_file(&lonely, "native-run.json", "{\"status\":\"done\"}");

    let report = run(&tree.options(false)).unwrap();

    let kept = report
        .kept
        .iter()
        .find(|issue| issue.path.contains("lonely"))
        .unwrap();
    assert_eq!(kept.reason, NATIVE_WITHOUT_STATE_REASON);
}

#[test]
fn apply_moves_exactly_the_legacy_files_and_writes_a_manifest() {
    let tree = legacy_tree("archive-apply");
    let before = tree.files();
    let report = run(&tree.options(true)).unwrap();
    assert!(report.applied && report.errors.is_empty());
    let archive = report.archive_dir.clone().unwrap();
    assert!(archive.starts_with(tree.state().join("legacy-archive")));
    let after = tree.files();
    for name in MOVED {
        let base = if name.starts_with("TODO/") || name.starts_with("Pipelines/") {
            tree.vault()
        } else {
            tree.state()
        };
        assert!(!base.join(name).exists(), "{name} should have moved");
        assert!(archive.join(name).is_file(), "{name} should be archived");
    }
    for name in STAYING {
        let found = after.iter().any(|file| file == name);
        assert!(found, "{name} should have stayed");
    }
    assert!(!tree.vault().join("TODO").exists());
    let moved_total = MOVED.len();
    let archived: Vec<_> = after
        .iter()
        .filter(|file| file.starts_with("legacy-archive/") && !file.ends_with(MANIFEST_FILE))
        .collect();
    assert_eq!(archived.len(), moved_total);
    let created = [
        MANIFEST_FILE,
        crate::models::constants::daemon_lock::DAEMON_LOCK_FILE,
    ]
    .len();
    assert_eq!(after.len(), before.len() + created);
    let manifest: LegacyArchiveReport =
        serde_json::from_str(&fs::read_to_string(archive.join(MANIFEST_FILE)).unwrap()).unwrap();
    assert_eq!(manifest.entries.len(), report.entries.len());
    assert!(manifest
        .entries
        .iter()
        .all(|entry| entry.destination.is_some() && entry.size <= manifest.total_size));
}

#[test]
fn a_second_apply_moves_nothing_and_creates_no_archive() {
    let tree = legacy_tree("archive-rerun");
    run(&tree.options(true)).unwrap();
    let after_first = tree.files();
    let again = run(&tree.options(true)).unwrap();
    assert!(again.entries.is_empty() && !again.applied);
    assert!(again.archive_dir.is_none());
    assert_eq!(tree.files(), after_first);
    let archives = fs::read_dir(tree.state().join("legacy-archive"))
        .unwrap()
        .count();
    assert_eq!(archives, 1);
}

#[test]
fn the_importers_run_before_anything_moves() {
    let tree = legacy_tree("archive-imports");
    let report = run(&tree.options(true)).unwrap();
    assert!(report.errors.is_empty());
    let database =
        aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(&tree.state())).unwrap();
    let count = |sql: &str| -> i64 {
        database
            .read(|connection| Ok(connection.query_row(sql, [], |row| row.get(0))?))
            .unwrap()
    };
    assert_eq!(count("SELECT COUNT(*) FROM tickets"), 1);
    assert_eq!(count("SELECT COUNT(*) FROM runs"), 1);
    assert_eq!(count("SELECT COUNT(*) FROM flows"), 1);
    assert_eq!(count("SELECT COUNT(*) FROM sessions"), 1);
    assert_eq!(
        count("SELECT COUNT(*) FROM meta WHERE key = 'dispatcher_state'"),
        1
    );
}

#[test]
fn a_category_with_an_import_failure_is_refused_until_forced() {
    let tree = legacy_tree("archive-failure");
    let broken = write_file(
        &tree.vault(),
        "Pipelines/game/GH-2/run-2/run-state.json",
        "{ not json",
    );
    let refused = run(&tree.options(true)).unwrap();
    assert!(refused
        .blocked
        .iter()
        .any(|issue| issue.category == ArchiveCategory::Runs
            && issue.path.ends_with("run-state.json")));
    assert!(broken.exists());
    assert!(tree
        .vault()
        .join("Pipelines/game/GH-1/run-1/run-state.json")
        .exists());
    assert!(!tree.vault().join("TODO").exists());
    assert!(refused
        .entries
        .iter()
        .all(|entry| entry.category != ArchiveCategory::Runs));
    let mut forced = tree.options(true);
    forced.force = true;
    let report = run(&forced).unwrap();
    assert!(report.errors.is_empty());
    assert!(!broken.exists());
    assert!(!tree
        .vault()
        .join("Pipelines/game/GH-1/run-1/run-state.json")
        .exists());
}

#[test]
fn a_flow_state_document_in_a_stage_folder_named_flow_is_not_moved() {
    let tree = legacy_tree("archive-flow-stage");
    let document = write_file(
        &tree.vault(),
        "Pipelines/game/GH-3/flow/state.json",
        STAGE_STATE,
    );
    let mut forced = tree.options(true);
    forced.force = true;
    let report = run(&forced).unwrap();
    assert!(document.is_file());
    assert!(report
        .kept
        .iter()
        .any(|issue| issue.path.ends_with("GH-3/flow/state.json")
            || issue.path.ends_with("GH-3\\flow\\state.json")));
}

#[test]
fn a_running_daemon_blocks_the_apply_but_not_the_dry_run() {
    let tree = legacy_tree("archive-daemon");
    let daemon = crate::daemon_lock::DaemonLock::acquire(&tree.state()).unwrap();
    let refused = run(&tree.options(true)).unwrap_err();
    assert!(format!("{refused:#}").contains("stop it first"));
    assert!(tree.vault().join("TODO").exists());
    assert!(run(&tree.options(false)).is_ok());
    drop(daemon);
    write_file(&tree.state(), "daemon.lock", "stale, no holder");
    assert!(run(&tree.options(true)).is_ok());
}

#[test]
fn a_missing_database_is_an_error_that_names_the_state_directory() {
    let root = TempWorkspace::new("archive-no-database");
    let options = LegacyArchiveOptions {
        vault_root: root.child("vault"),
        state_dir: root.child("state"),
        apply: false,
        force: false,
    };
    let error = format!("{:#}", run(&options).unwrap_err());
    assert!(error.contains("no state database"));
    assert!(!root.child("state/state.db").exists());
}

const NEW_NOTE: &str = include_str!("../../../aidp-tickets/tests/fixtures/legacy_todo/live_b.md");

fn ticket_count(tree: &Tree) -> i64 {
    let database =
        aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(&tree.state())).unwrap();
    database
        .read(|connection| {
            Ok(connection.query_row("SELECT COUNT(*) FROM tickets", [], |row| row.get(0))?)
        })
        .unwrap()
}

#[test]
fn a_note_created_after_the_import_blocks_the_archive_until_it_is_imported() {
    let tree = legacy_tree("archive-new-note");
    assert!(run(&tree.options(false)).unwrap().blocked.is_empty());
    write_file(&tree.vault(), "TODO/PixelHood/GH-389.md", NEW_NOTE);

    let planned = run(&tree.options(false)).unwrap();
    assert!(planned
        .blocked
        .iter()
        .any(|issue| issue.category == ArchiveCategory::Todo && issue.path.ends_with("GH-389.md")));
    assert!(planned
        .entries
        .iter()
        .all(|entry| entry.category != ArchiveCategory::Todo));
    assert_eq!(ticket_count(&tree), 1);

    let applied = run(&tree.options(true)).unwrap();
    assert!(applied.blocked.is_empty() && applied.errors.is_empty());
    assert_eq!(ticket_count(&tree), 2);
    assert!(!tree.vault().join("TODO").exists());
    let archived = applied
        .archive_dir
        .unwrap()
        .join("TODO/PixelHood/GH-389.md");
    assert_eq!(fs::read_to_string(archived).unwrap(), NEW_NOTE);
}

#[test]
fn unparsed_journal_lines_block_the_tickets_unless_forced() {
    let tree = legacy_tree("archive-bad-events");
    write_file(
        &tree.vault(),
        "TODO/.state/ticket-events.jsonl",
        "not json\n",
    );
    let refused = run(&tree.options(true)).unwrap();
    assert!(refused
        .blocked
        .iter()
        .any(|issue| issue.category == ArchiveCategory::Todo
            && issue.reason.contains("journal line")));
    assert!(tree.vault().join("TODO").exists());
    let mut forced = tree.options(true);
    forced.force = true;
    run(&forced).unwrap();
    assert!(!tree.vault().join("TODO").exists());
}

#[test]
fn a_note_with_no_parseable_frontmatter_blocks_the_tickets_unless_forced() {
    let tree = legacy_tree("archive-no-frontmatter");
    write_file(
        &tree.vault(),
        "TODO/PixelHood/GH-400.md",
        "just text, no frontmatter\n",
    );
    let refused = run(&tree.options(true)).unwrap();
    assert!(refused
        .blocked
        .iter()
        .any(|issue| issue.category == ArchiveCategory::Todo && issue.path.ends_with("GH-400.md")));
    assert!(tree.vault().join("TODO").exists());
    let mut forced = tree.options(true);
    forced.force = true;
    run(&forced).unwrap();
    assert!(!tree.vault().join("TODO").exists());
}

#[test]
fn attachments_under_the_ticket_folder_are_listed_and_moved_with_it() {
    let tree = legacy_tree("archive-attachments");
    write_file(&tree.vault(), "TODO/PixelHood/GH-378/shot.png", "png");
    let report = run(&tree.options(true)).unwrap();
    assert!(report
        .listed
        .iter()
        .any(|issue| issue.path.ends_with("shot.png")));
    assert!(report
        .archive_dir
        .unwrap()
        .join("TODO/PixelHood/GH-378/shot.png")
        .is_file());
}

#[test]
fn the_dispatcher_state_of_the_vault_is_imported_when_the_state_dir_has_none() {
    let tree = legacy_tree("archive-vault-dispatcher");
    fs::remove_file(tree.state().join("dispatcher.json")).unwrap();
    write_file(
        &tree.vault(),
        "TODO/.state/dispatcher.json",
        "{\"paused\": true, \"mode\": \"paused\"}",
    );
    run(&tree.options(true)).unwrap();
    let database =
        aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(&tree.state())).unwrap();
    let stored: String = database
        .read(|connection| {
            Ok(connection.query_row(
                "SELECT value FROM meta WHERE key = 'dispatcher_state'",
                [],
                |row| row.get(0),
            )?)
        })
        .unwrap();
    assert!(stored.contains("\"mode\": \"paused\""));
}

fn write_manifest_of(plan: &LegacyArchiveReport, folder: &Path, complete: bool) {
    let mut manifest = plan.clone();
    manifest.applied = true;
    manifest.complete = complete;
    manifest.archive_dir = Some(folder.to_path_buf());
    fs::create_dir_all(folder).unwrap();
    write_file(
        folder,
        MANIFEST_FILE,
        serde_json::to_string_pretty(&manifest).unwrap(),
    );
}

fn archive_folders(tree: &Tree) -> usize {
    fs::read_dir(tree.state().join("legacy-archive"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_dir())
                .count()
        })
        .unwrap_or(0)
}

#[test]
fn an_incomplete_archive_is_resumed_in_the_same_folder_and_its_manifest_is_kept() {
    let tree = legacy_tree("archive-resume");
    let plan = run(&tree.options(false)).unwrap();
    let folder = tree.state().join("legacy-archive").join("20200101T000000Z");
    write_manifest_of(&plan, &folder, false);

    let report = run(&tree.options(true)).unwrap();
    assert_eq!(report.archive_dir.as_deref(), Some(folder.as_path()));
    assert_eq!(archive_folders(&tree), 1);
    assert!(report.errors.is_empty() && report.complete);
    assert!(folder.join("TODO").is_dir());
    let kept = fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(PREVIOUS_MANIFEST_PREFIX)
        })
        .count();
    assert_eq!(kept, 1);
    let manifest: LegacyArchiveReport =
        serde_json::from_str(&fs::read_to_string(folder.join(MANIFEST_FILE)).unwrap()).unwrap();
    assert!(manifest.complete);
}

#[test]
fn a_complete_archive_is_never_resumed() {
    let tree = legacy_tree("archive-not-resumed");
    let plan = run(&tree.options(false)).unwrap();
    let folder = tree.state().join("legacy-archive").join("20200101T000000Z");
    write_manifest_of(&plan, &folder, true);
    let report = run(&tree.options(true)).unwrap();
    assert_ne!(report.archive_dir.as_deref(), Some(folder.as_path()));
    assert_eq!(archive_folders(&tree), 2);
}

fn count_of(database: &aidp_state::db::StateDb, table: &'static str) -> i64 {
    database
        .read(|connection| {
            Ok(
                connection.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                    row.get(0)
                })?,
            )
        })
        .unwrap()
}

#[test]
fn a_failing_ticket_import_does_not_skip_the_run_flow_and_session_imports() {
    let tree = legacy_tree("import-independent");
    let database = std::sync::Arc::new(aidp_state::db::StateDb::open_in(&tree.state()).unwrap());
    database
        .write(|transaction| {
            transaction.execute(
                "INSERT INTO meta (key, value) VALUES ('vault_root', '/another/vault')",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    aidp_state::vault_binding::bind_vault(&tree.vault(), database.clone());
    let issues =
        crate::legacy_archive::import_all(&database, &tree.vault(), &tree.state()).unwrap();
    aidp_state::vault_binding::unbind_vault(&tree.vault());
    assert!(issues.iter().any(|found| {
        found.category == crate::models::enums::ArchiveCategory::Todo
            && found.reason.contains("importing the legacy tickets")
    }));
    assert_eq!(count_of(&database, "tickets"), 0);
    assert_eq!(count_of(&database, "runs"), 1);
    assert_eq!(count_of(&database, "flows"), 1);
    assert_eq!(count_of(&database, "sessions"), 1);
}

#[test]
fn a_resumed_apply_writes_a_manifest_holding_what_the_earlier_apply_moved() {
    let tree = legacy_tree("archive-resume-cumulative");
    let plan = run(&tree.options(false)).unwrap();
    let folder = tree.state().join("legacy-archive").join("20200101T000000Z");
    let mut earlier = plan.clone();
    let done = earlier.entries.remove(0);
    let relocated = folder.join(&done.relative);
    fs::create_dir_all(relocated.parent().unwrap()).unwrap();
    fs::rename(&done.source, &relocated).unwrap();
    earlier.entries.insert(
        0,
        LegacyArchiveEntry {
            destination: Some(relocated),
            moved: vec![done.source.clone()],
            ..done.clone()
        },
    );
    write_manifest_of(&earlier, &folder, false);

    let report = run(&tree.options(true)).unwrap();
    assert!(report.complete, "{:?}", report.errors);
    let manifest: LegacyArchiveReport =
        serde_json::from_str(&fs::read_to_string(folder.join(MANIFEST_FILE)).unwrap()).unwrap();
    let carried = manifest
        .entries
        .iter()
        .find(|entry| entry.source == done.source)
        .expect("the earlier entry stays in the manifest");
    assert_eq!(carried.moved, vec![done.source.clone()]);
    assert!(carried.destination.is_some());
    assert!(manifest.entries.len() >= plan.entries.len());
    assert!(manifest.complete && manifest.errors.is_empty());
}

#[test]
fn the_folder_to_resume_is_the_one_whose_manifest_is_the_latest_not_the_last_by_name() {
    let tree = legacy_tree("archive-resume-order");
    let plan = run(&tree.options(false)).unwrap();
    let base = tree.state().join("legacy-archive");
    let older = base.join("20200101T000000Z-2");
    let newer = base.join("20200101T000000Z-10");
    for (folder, created_at) in [
        (&older, "2020-01-01T00:00:02+00:00"),
        (&newer, "2020-01-01T00:00:10+00:00"),
    ] {
        let mut stamped = plan.clone();
        stamped.created_at = created_at.to_string();
        write_manifest_of(&stamped, folder, false);
    }
    let report = run(&tree.options(true)).unwrap();
    assert_eq!(report.archive_dir.as_deref(), Some(newer.as_path()));
}

#[test]
fn an_unreadable_import_report_blocks_the_tickets() {
    let tree = legacy_tree("archive-bad-report");
    run(&tree.options(false)).unwrap();
    let database =
        aidp_state::db::StateDb::shared(&aidp_state::paths::db_path(&tree.state())).unwrap();
    database
        .write(|transaction| {
            Ok(aidp_state::meta::meta_set(
                transaction,
                aidp_tickets::models::constants::state_keys::META_IMPORT_REPORT,
                "not a report",
            )?)
        })
        .unwrap();

    let refused = run(&tree.options(true)).unwrap();

    assert!(refused
        .blocked
        .iter()
        .any(|issue| issue.category == ArchiveCategory::Todo
            && issue
                .reason
                .contains("the stored ticket import report cannot be read")));
    assert!(tree.vault().join("TODO").exists());
}
