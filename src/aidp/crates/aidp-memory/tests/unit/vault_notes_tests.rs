use super::*;
use crate::manager::MemoryManager;
use crate::models::enums::{memory_kind::MemoryKind, route::Route};
use crate::models::new_memory::NewMemory;
use crate::store::MemoryStore;

const PROJECT: &str = "pixelhood";
const TITLE: &str = "Vitesse du Rigidbody en FixedUpdate";
const TEXT: &str = "Passer par PlayerMotor.SetVelocity.";
const EDITED_TEXT: &str = "Passer par le moteur du joueur.";
const NOTE_RELATIVE: &str = "code/lesson/M-1-vitesse-du-rigidbody-en-fixedupdate.md";
const HAND_WRITTEN: &str = "---\nroute: art\n---\n\n# Palette du biome\n\nRampe froide.\n";
const BROKEN: &str = "pas de frontmatter";

fn add_memory(manager: &MemoryManager<'_>) -> String {
    let mut new = NewMemory::proposal(PROJECT, MemoryKind::Lesson, TITLE, TEXT);
    new.scope.route = Some(Route::Code);
    manager.add(new).unwrap().memory.id
}

fn only_memory(manager: &MemoryManager<'_>) -> Memory {
    manager
        .list(PROJECT, &Default::default())
        .unwrap()
        .remove(0)
}

#[test]
fn a_memory_is_exported_once_at_its_route_and_kind() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    assert_eq!(manager.sync_vault(PROJECT, dir.path()).unwrap().exported, 1);
    assert!(dir.path().join(NOTE_RELATIVE).is_file());
    let again = manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!(again, VaultSyncReport::default());
}

#[test]
fn an_edited_note_updates_the_memory() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let path = dir.path().join(NOTE_RELATIVE);
    let content = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, content.replace(TEXT, EDITED_TEXT)).unwrap();
    let report = manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!((report.imported, report.rejected.len()), (1, 0));
    assert_eq!(only_memory(&manager).text, EDITED_TEXT);
}

#[test]
fn a_note_set_to_archived_is_removed_and_never_rewritten() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let path = dir.path().join(NOTE_RELATIVE);
    let content = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        content.replace("status: proposed", "status: archived"),
    )
    .unwrap();
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!(only_memory(&manager).status, MemoryStatus::Archived);
    assert!(!path.exists());
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!(entry_files(dir.path()), 0);
}

#[test]
fn an_archived_memory_loses_its_existing_note() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    let id = add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let path = dir.path().join(NOTE_RELATIVE);
    assert!(path.is_file());
    manager.archive(PROJECT, &id).unwrap();
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert!(!path.exists());
    assert_eq!(entry_files(dir.path()), 0);
}

#[test]
fn a_deleted_note_leaves_an_archived_memory_alone() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    let id = add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    manager.archive(PROJECT, &id).unwrap();
    let before = manager.get(PROJECT, &id).unwrap().updated_at;
    std::fs::write(dir.path().join("autre.md"), HAND_WRITTEN).unwrap();
    let report = manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!(report.archived, 0);
    let after = manager.get(PROJECT, &id).unwrap();
    assert_eq!(
        (after.status, after.updated_at),
        (MemoryStatus::Archived, before)
    );
}

fn entry_files(root: &std::path::Path) -> usize {
    std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| if path.is_dir() { entry_files(&path) } else { 1 })
        .sum()
}

#[test]
fn a_deleted_note_archives_its_memory_when_other_notes_remain() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    std::fs::remove_file(dir.path().join(NOTE_RELATIVE)).unwrap();
    std::fs::write(dir.path().join("autre.md"), HAND_WRITTEN).unwrap();
    let report = manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!(report.archived, 1);
    assert_eq!(
        manager.get(PROJECT, "M-1").unwrap().status,
        MemoryStatus::Archived
    );
}

#[test]
fn an_empty_vault_never_archives() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let other = tempfile::tempdir().unwrap();
    let missing = other.path().join("absent");
    let report = manager.sync_vault(PROJECT, &missing).unwrap();
    assert_eq!((report.archived, report.exported), (0, 1));
    assert_eq!(only_memory(&manager).status, MemoryStatus::Proposed);
}

#[test]
fn a_hand_written_note_becomes_an_active_memory_with_an_id() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    let hand_written = dir.path().join("palette.md");
    std::fs::write(&hand_written, HAND_WRITTEN).unwrap();
    let report = manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!((report.created, report.rejected.len()), (1, 0));
    let memory = only_memory(&manager);
    assert_eq!(
        (memory.id.as_str(), memory.status, memory.scope.route),
        ("M-1", MemoryStatus::Active, Some(Route::Art))
    );
    assert!(!hand_written.exists());
    assert!(dir
        .path()
        .join("art/fact/M-1-palette-du-biome.md")
        .is_file());
}

#[test]
fn the_database_is_rebuilt_from_the_notes() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let fresh = MemoryStore::open_in_memory().unwrap();
    let rebuilt = MemoryManager::new(&fresh);
    let report = rebuilt.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!(report.created, 1);
    let memory = only_memory(&rebuilt);
    assert_eq!(
        (
            memory.id.as_str(),
            memory.title.as_str(),
            memory.text.as_str()
        ),
        ("M-1", TITLE, TEXT)
    );
    assert_eq!(
        rebuilt.sync_vault(PROJECT, dir.path()).unwrap(),
        VaultSyncReport::default()
    );
}

#[test]
fn a_broken_note_is_reported_kept_and_does_not_archive() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let path = dir.path().join(NOTE_RELATIVE);
    std::fs::write(&path, BROKEN).unwrap();
    let report = manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!((report.rejected.len(), report.archived), (1, 0));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), BROKEN);
    assert_eq!(only_memory(&manager).status, MemoryStatus::Proposed);
}

const RETITLED: &str = "Vitesse du moteur";
const RETITLED_RELATIVE: &str = "code/lesson/M-1-vitesse-du-moteur.md";

#[test]
fn a_folder_that_cannot_be_listed_is_reported() {
    let listing = note_files(Path::new("bad\0name"));
    assert_eq!((listing.notes.len(), listing.unreadable.len()), (0, 1));
}

#[test]
fn a_partial_listing_never_archives_nor_rewrites_a_missing_note() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let listing = Listing {
        notes: vec![(dir.path().join("autre.md"), Ok(HAND_WRITTEN.to_string()))],
        unreadable: vec![IngestRejection {
            file: NOTE_RELATIVE.to_string(),
            reason: "locked".to_string(),
        }],
    };
    std::fs::remove_file(dir.path().join(NOTE_RELATIVE)).unwrap();
    std::fs::write(dir.path().join("autre.md"), HAND_WRITTEN).unwrap();
    let report = manager
        .sync_listing(PROJECT, dir.path(), || listing)
        .unwrap();
    assert_eq!((report.archived, report.rejected.len()), (0, 1));
    assert!(!dir.path().join(NOTE_RELATIVE).exists());
}

#[test]
fn a_listed_note_that_cannot_be_read_stops_archiving() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    std::fs::remove_file(dir.path().join(NOTE_RELATIVE)).unwrap();
    std::fs::write(dir.path().join("autre.md"), HAND_WRITTEN).unwrap();
    let listing = Listing {
        notes: vec![
            (dir.path().join("autre.md"), Ok(HAND_WRITTEN.to_string())),
            (
                dir.path().join("vitesse.md"),
                Err(std::io::Error::other("locked")),
            ),
        ],
        unreadable: Vec::new(),
    };
    let report = manager
        .sync_listing(PROJECT, dir.path(), || listing)
        .unwrap();
    assert_eq!((report.archived, report.rejected.len()), (0, 1));
}

#[test]
fn a_memory_added_after_the_listing_is_not_archived() {
    let dir = tempfile::tempdir().unwrap();
    let database = tempfile::tempdir().unwrap();
    let store = MemoryStore::open(&database.path().join("memory.db")).unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let other_store = MemoryStore::open(&database.path().join("memory.db")).unwrap();
    let other = MemoryManager::new(&other_store);
    let concurrent = || {
        let listing = note_files(dir.path());
        let new = NewMemory::proposal(PROJECT, MemoryKind::Fact, "Palette", "Rampe froide.");
        other.add(new).unwrap();
        other.sync_vault(PROJECT, dir.path()).unwrap();
        listing
    };
    let report = manager
        .sync_listing(PROJECT, dir.path(), concurrent)
        .unwrap();
    assert_eq!(report.archived, 0);
    assert_eq!(
        manager.get(PROJECT, "M-2").unwrap().status,
        MemoryStatus::Proposed
    );
}

#[test]
fn a_failed_write_keeps_the_previous_note_and_the_next_sync_recovers() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let previous = dir.path().join(NOTE_RELATIVE);
    let content = std::fs::read_to_string(&previous).unwrap();
    std::fs::write(&previous, content.replace(TITLE, RETITLED)).unwrap();
    let target = dir.path().join(RETITLED_RELATIVE);
    std::fs::create_dir(&target).unwrap();
    assert!(manager.sync_vault(PROJECT, dir.path()).is_err());
    assert!(previous.is_file());
    std::fs::remove_dir(&target).unwrap();
    let report = manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!((report.exported, report.archived), (1, 0));
    assert_eq!(only_memory(&manager).title, RETITLED);
    assert_eq!(entry_files(dir.path()), 1);
}

#[test]
fn a_hand_written_note_whose_export_failed_is_not_created_twice() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    std::fs::write(dir.path().join("palette.md"), HAND_WRITTEN).unwrap();
    let target = dir.path().join("art/fact/M-1-palette-du-biome.md");
    std::fs::create_dir_all(&target).unwrap();
    assert!(manager.sync_vault(PROJECT, dir.path()).is_err());
    std::fs::remove_dir(&target).unwrap();
    let report = manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!((report.created, report.exported), (0, 1));
    assert_eq!(only_memory(&manager).id, "M-1");
}

#[test]
fn a_note_renamed_only_by_case_is_not_lost() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let path = dir.path().join(NOTE_RELATIVE);
    let renamed = path.with_file_name("M-1-VITESSE-DU-RIGIDBODY-EN-FIXEDUPDATE.md");
    std::fs::rename(&path, renamed).unwrap();
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    assert_eq!(entry_files(dir.path()), 1);
}

#[test]
fn a_copied_note_is_rejected_and_nothing_is_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    add_memory(&manager);
    manager.sync_vault(PROJECT, dir.path()).unwrap();
    let original = dir.path().join(NOTE_RELATIVE);
    let content = std::fs::read_to_string(&original).unwrap();
    let copy = original.with_file_name("M-1-zz-copie.md");
    let edited = content.replace(TEXT, EDITED_TEXT);
    std::fs::write(&copy, &edited).unwrap();
    for _ in 0..2 {
        let report = manager.sync_vault(PROJECT, dir.path()).unwrap();
        assert_eq!((report.imported, report.rejected.len()), (0, 1));
    }
    assert_eq!(std::fs::read_to_string(&original).unwrap(), content);
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), edited);
    assert_eq!(only_memory(&manager).text, TEXT);
}
