use super::*;
use crate::test_support::{fixture_project, PROJECT};
use aidp_testkit::write_file::write_file;

const AIDP_DOCUMENTS: [&str; 2] = ["skill/docs/agents-reference.md", "src/aidp/docs/flows.md"];

fn run(store: &MemoryStore, project: &ProjectRef, full: bool) -> IndexReport {
    Indexer::new(store)
        .index(
            project,
            &IndexOptions {
                full,
                ..Default::default()
            },
        )
        .unwrap()
}

#[test]
fn first_pass_indexes_sources_and_ignores_library() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    let store = MemoryStore::open_in_memory().unwrap();
    let report = run(&store, &project, false);
    assert_eq!(report.indexed, 5);
    assert_eq!(report.updated, 0);
    assert!(report.chunks >= 8);
    let junk: i64 = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM chunks WHERE path LIKE '%Library%'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(junk, 0);
}

#[test]
fn the_documents_of_the_aidp_repository_are_indexed() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    for path in AIDP_DOCUMENTS {
        write_file(dir.path(), path, "# Pipelines\nCatalogue des pipelines.\n");
    }
    let store = MemoryStore::open_in_memory().unwrap();
    run(&store, &project, false);
    for path in AIDP_DOCUMENTS {
        let chunks: i64 = store
            .read(|c| {
                Ok(c.query_row(
                    "SELECT COUNT(*) FROM chunks WHERE source = 'doc' AND path = ?1",
                    [path],
                    |r| r.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(chunks, 1, "{path}");
    }
}

#[test]
fn second_pass_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    let store = MemoryStore::open_in_memory().unwrap();
    let first = run(&store, &project, false);
    let second = run(&store, &project, false);
    assert_eq!((second.indexed, second.updated, second.removed), (0, 0, 0));
    assert_eq!(second.unchanged, first.indexed);
    assert_eq!(second.chunks, first.chunks);
}

#[test]
fn edited_file_is_rechunked_and_deleted_file_loses_its_chunks() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    let store = MemoryStore::open_in_memory().unwrap();
    run(&store, &project, false);
    write_file(
        dir.path(),
        "Docs/GameDesign/boss.md",
        "# Boss\nNouveau texte du gardien, plus long qu'avant.\n",
    );
    std::fs::remove_file(dir.path().join("Assets/Scripts/Health.cs")).unwrap();
    let report = run(&store, &project, false);
    assert_eq!(report.updated, 1);
    assert_eq!(report.removed, 1);
    let health: i64 = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM chunks WHERE path LIKE '%Health.cs'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(health, 0);
    let stale_fts: i64 = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM chunks_fts WHERE chunks_fts MATCH 'points'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(stale_fts, 0);
}

#[test]
fn full_pass_rechunks_everything() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    let store = MemoryStore::open_in_memory().unwrap();
    let first = run(&store, &project, false);
    let again = run(&store, &project, true);
    assert_eq!(again.updated, first.indexed);
    assert_eq!(again.unchanged, 0);
}

#[test]
fn code_chunks_carry_split_identifier_tokens() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    let store = MemoryStore::open_in_memory().unwrap();
    run(&store, &project, false);
    let idents: String = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT idents FROM chunks WHERE title = 'PlayerMovement.Jump'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert!(idents.contains("apply"));
    assert!(idents.contains("damage"));
}

#[test]
fn extra_roots_feed_knowledge_skipping_journals_and_missing_ones_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let vault = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    write_file(
        vault.path(),
        "Knowledge/fixture/plan.md",
        "# Plan\nRefaire le saut.\n",
    );
    write_file(
        vault.path(),
        "Knowledge/fixture/_journal/2026-11/day.md",
        "# Journal\nRefaire le saut.\n",
    );
    let store = MemoryStore::open_in_memory().unwrap();
    let report = Indexer::new(&store)
        .index(
            &project,
            &IndexOptions {
                sources: vec![Source::Ticket, Source::Knowledge],
                extra_roots: vec![IndexRoot {
                    source: Source::Knowledge,
                    dir: vault.path().join("Knowledge/fixture"),
                    prefix: "Knowledge/fixture".into(),
                }],
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(report.indexed, 1);
    assert_eq!(report.skipped_sources, [Source::Ticket]);
    let path: String = store
        .read(|c| {
            Ok(c.query_row(
                "SELECT path FROM chunks WHERE source = 'knowledge'",
                [],
                |r| r.get(0),
            )?)
        })
        .unwrap();
    assert_eq!(path, "Knowledge/fixture/plan.md");
    assert_eq!(store.stats(PROJECT).unwrap().files, 1);
}

#[test]
fn missing_project_directory_is_not_found() {
    let store = MemoryStore::open_in_memory().unwrap();
    let project = ProjectRef {
        key: "x".into(),
        root: "Z:/does/not/exist".into(),
    };
    let error = Indexer::new(&store)
        .index(&project, &IndexOptions::default())
        .unwrap_err();
    assert!(matches!(error, MemoryError::NotFound(_)));
}

const OVERSIZED_PATH: &str = "Docs/GameDesign/huge.md";
const OVERSIZED_LINES: usize = 3000;

fn chunk_count(store: &MemoryStore, pattern: &str) -> i64 {
    store
        .read(|c| {
            Ok(c.query_row(
                "SELECT COUNT(*) FROM chunks WHERE path LIKE ?1",
                [pattern],
                |r| r.get(0),
            )?)
        })
        .unwrap()
}

/// Without the oversized set the vanished pass deletes the chunks and reports one removal.
#[test]
fn a_file_over_the_size_cap_keeps_its_indexed_chunks_and_is_not_counted_removed() {
    let dir = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    write_file(
        dir.path(),
        OVERSIZED_PATH,
        "# Huge\nA line of design text that fills the file.\n".repeat(OVERSIZED_LINES),
    );
    let store = MemoryStore::open_in_memory().unwrap();
    run(&store, &project, false);
    let before = chunk_count(&store, "%huge.md");
    assert!(before > 0);

    let previous = aidp_core::settings::current();
    let mut lowered = (*previous).clone();
    lowered.memory.max_file_bytes = aidp_core::models::constants::settings_limits::MIN_FILE_BYTES;
    aidp_core::settings::install(lowered);
    let report = run(&store, &project, false);
    aidp_core::settings::install((*previous).clone());

    assert_eq!(report.removed, 0);
    assert_eq!(chunk_count(&store, "%huge.md"), before);
}

#[test]
fn a_folder_that_cannot_be_listed_keeps_its_indexed_chunks() {
    let dir = tempfile::tempdir().unwrap();
    let vault = tempfile::tempdir().unwrap();
    let project = fixture_project(dir.path());
    write_file(
        vault.path(),
        "Knowledge/plan.md",
        "# Plan\nRefaire le saut.\n",
    );
    let store = MemoryStore::open_in_memory().unwrap();
    let index = |folder: PathBuf| {
        Indexer::new(&store)
            .index(
                &project,
                &IndexOptions {
                    sources: vec![Source::Knowledge],
                    extra_roots: vec![IndexRoot {
                        source: Source::Knowledge,
                        dir: folder,
                        prefix: "Knowledge".into(),
                    }],
                    ..Default::default()
                },
            )
            .unwrap()
    };
    index(vault.path().join("Knowledge"));
    let report = index(vault.path().join("bad\0name"));
    assert_eq!(report.removed, 0);
    assert_eq!(chunk_count(&store, "Knowledge/plan.md"), 1);
}
