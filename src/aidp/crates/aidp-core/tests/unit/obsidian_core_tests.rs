use super::*;

#[test]
fn yaml_scalars_are_quoted_only_when_needed() {
    assert_eq!(yaml_str("PIXEL-1234"), "PIXEL-1234");
    assert_eq!(yaml_str("dev-csharp"), "dev-csharp");
    // A leading underscore starts no YAML construct, but `_no-ticket` next
    // to `[a, b]` lists reads better quoted, and `off`/`no` are YAML booleans.
    assert_eq!(yaml_str("_no-ticket"), "\"_no-ticket\"");
    assert_eq!(yaml_str("off"), "\"off\"");
    assert_eq!(yaml_str("a: b"), "\"a: b\"");
}

#[test]
fn tags_drop_characters_obsidian_cannot_parse() {
    assert_eq!(tag_safe("dev-csharp"), "dev-csharp");
    assert_eq!(tag_safe("aidp/repo/cheat alerts"), "aidp/repo/cheat-alerts");
    assert_eq!(tag_safe("PIXEL+1234"), "PIXEL-1234");
}

// Stage folders repeat across runs, so a bare `[[plan]]` would be ambiguous:
// links must carry the full vault-relative path.
#[test]
fn links_are_vault_absolute_and_drop_the_md_extension() {
    let vault = Path::new("/vault");
    let note = Path::new("/vault/Pipelines/repo/PIXEL-1/run-x/plan/_plan.md");
    assert_eq!(
        link_or_text(vault, note, "plan"),
        "[[Pipelines/repo/PIXEL-1/run-x/plan/_plan|plan]]"
    );
}

#[test]
fn multiline_summaries_cannot_break_the_surrounding_markdown() {
    assert_eq!(inline("a\nb | c"), "a b \\| c");
}

#[test]
fn write_if_changed_leaves_identical_files_untouched() {
    let dir = std::env::temp_dir().join(format!("aidp-obs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("n.md");

    assert_eq!(write_if_changed(&f, "one"), Ok(true));
    let first = std::fs::metadata(&f).unwrap().modified().unwrap();
    assert_eq!(write_if_changed(&f, "one"), Ok(false));
    assert_eq!(std::fs::metadata(&f).unwrap().modified().unwrap(), first);

    assert_eq!(write_if_changed(&f, "two"), Ok(true));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
}

#[test]
fn features_index_splits_active_from_superseded_with_a_replacement_link() {
    let root = std::env::temp_dir().join(format!(
        "aidp-obs-features-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let vault_root = root.join("vault");
    let knowledge_dir = vault_root.join("Knowledge").join("repo");
    let features_dir = crate::knowledge::features_dir(&knowledge_dir);
    std::fs::create_dir_all(&features_dir).unwrap();

    std::fs::write(
        features_dir.join("plafond-de-retrait-v2.md"),
        "---\nfeature: Plafond de retrait v2\nslug: plafond-de-retrait-v2\nstatus: active\n---\n\n# Plafond de retrait v2\n",
    )
    .unwrap();
    std::fs::write(
        features_dir.join("plafond-de-retrait.md"),
        "---\nfeature: Plafond de retrait\nslug: plafond-de-retrait\nstatus: deprecated\nvalid_until: 2026-02-01\nsuperseded_by: plafond-de-retrait-v2\n---\n\n# Plafond de retrait\n",
    )
    .unwrap();

    let features = crate::knowledge::list(&knowledge_dir);
    write_knowledge_features_note(&vault_root, &knowledge_dir, "repo", &features, &SystemClock)
        .unwrap();

    let note = std::fs::read_to_string(vault::index_note(&features_dir)).unwrap();
    assert!(note.contains("## Features actives"));
    assert!(note.contains("## Historique — supersédées"));
    assert!(note.contains("Remplacée par"));

    // The active feature must not appear in the history table, and vice
    // versa — cheaply checked by section-relative position.
    let active_pos = note.find("## Features actives").unwrap();
    let history_pos = note.find("## Historique").unwrap();
    assert!(note[active_pos..history_pos].contains("Plafond de retrait v2"));
    assert!(!note[active_pos..history_pos].contains("Plafond de retrait\n"));
    assert!(note[history_pos..].contains("Plafond de retrait v2")); // as the replacement link

    let _ = std::fs::remove_dir_all(&root);
}

/// A directory standing where the note should go makes the write fail on
/// every OS, and the error names the path it could not write.
#[test]
fn write_if_changed_reports_a_path_it_cannot_write() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("obsidian");
    let blocked_note = workspace.child("note.md");
    std::fs::create_dir_all(&blocked_note).unwrap();

    let error = write_if_changed(&blocked_note, "content").unwrap_err();

    assert!(error.contains("note.md"), "unexpected error: {error}");
}

#[test]
fn the_index_reuses_the_count_the_caller_already_read() {
    let workspace = aidp_testkit::temp_workspace::TempWorkspace::new("obsidian-index");
    let vault_root = workspace.child("vault");
    let project = vault_root
        .join(aidp_util::names::KNOWLEDGE_DIR)
        .join("repo");
    std::fs::create_dir_all(&project).unwrap();

    write_knowledge_index(&vault_root, &[(project, 7)], &SystemClock).unwrap();

    let root = vault_root.join(aidp_util::names::KNOWLEDGE_DIR);
    let note = std::fs::read_to_string(vault::index_note(&root)).unwrap();
    assert!(note.contains("| 7 | 0 |"), "unexpected index: {note}");
}
