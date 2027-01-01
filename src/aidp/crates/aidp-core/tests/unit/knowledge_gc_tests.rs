use super::*;
use std::ops::Deref;

/// A temporary fixture directory that owns a TempWorkspace guard.
/// This wrapper ensures the directory is cleaned up even on panic.
struct FixtureDir {
    workspace: aidp_testkit::temp_workspace::TempWorkspace,
}

impl Deref for FixtureDir {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.workspace.path()
    }
}

fn fixture(name: &str) -> FixtureDir {
    let workspace =
        aidp_testkit::temp_workspace::TempWorkspace::new(&format!("knowledge-gc-{name}"));
    std::fs::create_dir_all(crate::knowledge::features_dir(workspace.path())).unwrap();
    FixtureDir { workspace }
}

fn write_feature(dir: &Path, file: &str, body: &str) {
    std::fs::write(crate::knowledge::features_dir(dir).join(file), body).unwrap();
}

#[test]
fn two_notes_sharing_a_name_fork_the_third_unrelated_note_does_not() {
    let dir = fixture("forks");
    write_feature(
        &dir,
        "auto-exclusion.md",
        "---\nfeature: Auto Exclusion Joueur\nslug: auto-exclusion\nupdated: 2026-01-01\n---\n\n# Auto Exclusion Joueur\n",
    );
    write_feature(
        &dir,
        "autoexclusion.md",
        "---\nfeature: Auto Exclusion Joueur\nslug: autoexclusion\nupdated: 2026-03-01\n---\n\n# Auto Exclusion Joueur (bis)\n",
    );
    write_feature(
        &dir,
        "limites-de-depot.md",
        "---\nfeature: Limites de depot\nslug: limites-de-depot\n---\n\n# Limites de depot\n",
    );

    let r = report(&dir, &dir);
    assert_eq!(r.forks.len(), 1, "{:?}", r.forks);
    let group = &r.forks[0];
    assert_eq!(group.slugs, vec!["auto-exclusion", "autoexclusion"]);
    assert!(
        !group.slugs.contains(&"limites-de-depot".to_string()),
        "the unrelated third note must never join the fork group"
    );
    // The more recently updated note (autoexclusion, 2026-03-01) is
    // suggested as the survivor.
    assert_eq!(
        group.suggested_command,
        "aidp knowledge supersede --slug auto-exclusion --by autoexclusion"
    );
    assert!(r.dangling.is_empty());
    assert!(r.all_files_gone.is_empty());
}

#[test]
fn a_dead_superseded_by_pointer_is_reported_as_dangling() {
    let dir = fixture("dangling");
    write_feature(
        &dir,
        "old-note.md",
        "---\nfeature: Old Note\nslug: old-note\nstatus: deprecated\nsuperseded_by: inexistant\n---\n\n# Old Note\n",
    );

    let r = report(&dir, &dir);
    assert_eq!(r.dangling.len(), 1, "{:?}", r.dangling);
    assert!(r.dangling[0].contains("old-note"));
    assert!(r.dangling[0].contains("inexistant"));
    assert!(r.forks.is_empty());
}

#[test]
fn a_note_without_files_never_appears_in_all_files_gone() {
    let dir = fixture("no-files");
    write_feature(
        &dir,
        "no-files-declared.md",
        "---\nfeature: No Files Declared\nslug: no-files-declared\n---\n\n# No Files Declared\n",
    );
    write_feature(
        &dir,
        "files-really-gone.md",
        "---\nfeature: Files Really Gone\nslug: files-really-gone\nfiles: [src/does/not/exist.rs]\n---\n\n# Files Really Gone\n",
    );

    // `dir` itself has no `src/does/not/exist.rs`, so the declared-files
    // note is a genuine hit; the files-less note must never be reported,
    // no matter what the workspace looks like.
    let r = report(&dir, &dir);
    assert!(!r.all_files_gone.contains(&"no-files-declared".to_string()));
    assert!(r.all_files_gone.contains(&"files-really-gone".to_string()));
}

#[test]
fn report_never_writes_to_disk() {
    let dir = fixture("read-only");
    write_feature(
        &dir,
        "auto-exclusion.md",
        "---\nfeature: Auto Exclusion\nslug: auto-exclusion\n---\n\n# Auto Exclusion\n",
    );
    write_feature(
        &dir,
        "autoexclusion.md",
        "---\nfeature: Auto Exclusion\nslug: autoexclusion\nsuperseded_by: inexistant\nstatus: deprecated\n---\n\n# Auto Exclusion\n",
    );

    let features = crate::knowledge::features_dir(&dir);
    let before: Vec<(std::path::PathBuf, Vec<u8>)> = std::fs::read_dir(&features)
        .unwrap()
        .flatten()
        .map(|e| (e.path(), std::fs::read(e.path()).unwrap()))
        .collect();

    let _ = report(&dir, &dir);

    let after: Vec<(std::path::PathBuf, Vec<u8>)> = std::fs::read_dir(&features)
        .unwrap()
        .flatten()
        .map(|e| (e.path(), std::fs::read(e.path()).unwrap()))
        .collect();

    assert_eq!(
        before.len(),
        after.len(),
        "report() must not create or delete any file"
    );
    for (path, bytes) in &before {
        let still = after.iter().find(|(p, _)| p == path);
        assert_eq!(
            still.map(|(_, b)| b),
            Some(bytes),
            "content of {path:?} must be byte-for-byte unchanged after report()"
        );
    }
}
