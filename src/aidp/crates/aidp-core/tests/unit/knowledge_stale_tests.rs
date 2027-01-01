use super::*;
use aidp_testkit::temp_workspace::TempWorkspace;

fn note(slug: &str, updated: Option<&str>) -> FeatureNote {
    FeatureNote {
        path: PathBuf::from(format!("{slug}.md")),
        slug: slug.to_string(),
        name: slug.replace('-', " "),
        aliases: Vec::new(),
        status: "active".into(),
        tickets: Vec::new(),
        updated: updated.map(|s| s.to_string()),
        area: None,
        files: Vec::new(),
        valid_until: None,
        superseded_by: None,
        findings: Vec::new(),
        bytes: 0,
        guard_off: false,
    }
}

#[test]
fn classify_flags_the_late_note_ignores_the_fresh_one_and_skips_notes_without_files() {
    let mut up_to_date = note("up-to-date", Some("2026-03-01"));
    up_to_date.files = vec!["src/a.rs".to_string()];

    let mut late = note("late-by-120-days", Some("2026-01-01"));
    late.files = vec!["src/b.rs".to_string()];

    let mut files_gone = note("files-gone", Some("2026-01-01"));
    files_gone.files = vec!["src/c.rs".to_string(), "src/d.rs".to_string()];

    // No `files:` at all — must never appear in the result, even though
    // its `updated:` is just as old as `files_gone`'s.
    let never_a_false_positive = note("no-files-declared", Some("2020-01-01"));

    let input = vec![
        (
            up_to_date,
            vec![(
                "src/a.rs".to_string(),
                Some("2026-03-01T00:00:00Z".to_string()),
            )],
        ),
        (
            late,
            vec![(
                "src/b.rs".to_string(),
                Some("2026-05-01T00:00:00Z".to_string()),
            )],
        ),
        (
            files_gone,
            vec![
                ("src/c.rs".to_string(), None),
                ("src/d.rs".to_string(), None),
            ],
        ),
        (never_a_false_positive, Vec::new()),
    ];

    let out = classify(&input);
    assert_eq!(
        out.len(),
        3,
        "the note without files: must be absent, never a false positive: {out:?}"
    );
    assert!(
        !out.iter().any(|s| s.slug == "no-files-declared"),
        "{out:?}"
    );

    let ud = out.iter().find(|s| s.slug == "up-to-date").unwrap();
    assert_eq!(ud.days_behind, 0);
    assert!(ud.missing_files.is_empty());

    let lt = out.iter().find(|s| s.slug == "late-by-120-days").unwrap();
    assert_eq!(lt.days_behind, 120, "Jan 1 -> May 1 is 120 days");
    assert!(lt.missing_files.is_empty());

    let fg = out.iter().find(|s| s.slug == "files-gone").unwrap();
    assert_eq!(fg.missing_files, vec!["src/c.rs", "src/d.rs"]);
}

#[test]
fn stale_on_a_directory_without_git_returns_empty_and_does_not_error() {
    // This IS the non-blocking contract: a knowledge base whose workspace
    // is not a git repository (or has no git at all) must produce no
    // signal, not a false "everything is missing", and must never panic
    // or return an error type.
    let temp_ws = TempWorkspace::new("stale-no-git");
    let ws = temp_ws.path().to_path_buf();
    let knowledge_dir = ws.join("Knowledge");
    let features = crate::knowledge::features_dir(&knowledge_dir);
    std::fs::create_dir_all(&features).unwrap();
    // A real file, actually present on disk, so a false "missing" would
    // be caused only by mishandling the git-absent case.
    std::fs::write(ws.join("real.rs"), "fn main() {}").unwrap();
    std::fs::write(
        features.join("some-feature.md"),
        "---\nfeature: Some Feature\nslug: some-feature\nupdated: 2020-01-01\nfiles: [real.rs]\n---\n\n# Some Feature\n",
    )
    .unwrap();

    let runner = crate::fake_ports::FakeRunner::default();
    let out = stale_with(&knowledge_dir, &ws, &crate::git::GitRunner(&runner));
    assert!(
        out.is_empty(),
        "a non-git workspace must yield no signal at all: {out:?}"
    );

    let _ = std::fs::remove_dir_all(&ws);
}

#[test]
fn load_cache_degrades_to_empty_without_touching_git() {
    let temp_ws = TempWorkspace::new("stale-cache");
    let dir = temp_ws.path().to_path_buf();

    // No cache file yet.
    assert!(load_cache(&dir).is_empty());

    let payload = vec![StaleNote {
        slug: "x".into(),
        path: dir.join("Features/x.md"),
        updated: Some("2026-01-01".into()),
        newest_change: Some("2026-06-01T00:00:00Z".into()),
        days_behind: 151,
        missing_files: Vec::new(),
    }];
    std::fs::write(cache_path(&dir), serde_json::to_string(&payload).unwrap()).unwrap();
    let loaded = load_cache(&dir);
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].slug, "x");

    let _ = std::fs::remove_dir_all(&dir);
}
