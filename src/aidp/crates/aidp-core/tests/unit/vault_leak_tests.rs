use super::*;

#[test]
fn test_detect_empty_when_vault_not_configured() {
    let paths = vec![
        "Pipelines/ai-dev-pipeline-v7/loc-46/20260922-120724-7dd8/implement/file.md".to_string(),
        "Knowledge/ai-dev-pipeline-v7/architecture.md".to_string(),
    ];

    let leaks = detect(&paths, false);
    assert!(leaks.is_empty());
}

#[test]
fn test_detect_pipelines_path() {
    let paths = vec![
        "Pipelines/ai-dev-pipeline-v7/LOC-12/20260918-091530-03b0/implement/T3.md".to_string(),
    ];
    let leaks = detect(&paths, true);

    assert_eq!(leaks.len(), 1);
    assert_eq!(leaks[0].kind, LeakKind::RunArtifact);
    assert_eq!(
        leaks[0].path,
        "Pipelines/ai-dev-pipeline-v7/LOC-12/20260918-091530-03b0/implement/T3.md"
    );
}

#[test]
fn test_detect_backslash_pipelines_path() {
    let paths = vec!["Pipelines\\ai-dev-pipeline-v7\\implement\\file.md".to_string()];
    let leaks = detect(&paths, true);

    assert_eq!(leaks.len(), 1);
    assert_eq!(leaks[0].kind, LeakKind::RunArtifact);
}

#[test]
fn test_detect_knowledge_path() {
    let paths = vec!["Knowledge/ai-dev-pipeline-v7/architecture.md".to_string()];
    let leaks = detect(&paths, true);

    assert_eq!(leaks.len(), 1);
    assert_eq!(leaks[0].kind, LeakKind::KnowledgeNote);
}

#[test]
fn test_detect_legacy_pipelines_path() {
    let paths = vec![".aidp/pipelines/x/y.json".to_string()];
    let leaks = detect(&paths, true);

    assert_eq!(leaks.len(), 1);
    assert_eq!(leaks[0].kind, LeakKind::LegacyRunArtifact);
}

#[test]
fn test_detect_legacy_knowledge_path() {
    let paths = vec![".aidp/knowledge/doc.md".to_string()];
    let leaks = detect(&paths, true);

    assert_eq!(leaks.len(), 1);
    assert_eq!(leaks[0].kind, LeakKind::LegacyRunArtifact);
}

#[test]
fn test_no_false_positive_for_source_file() {
    let paths = vec!["src/Pipelines/Runner.cs".to_string()];
    let leaks = detect(&paths, true);

    assert!(
        leaks.is_empty(),
        "src/Pipelines/... is a source file, not a leak"
    );
}

#[test]
fn test_no_false_positive_for_rust_module() {
    let paths = vec!["rust/crates/aidp-core/src/pipeline.rs".to_string()];
    let leaks = detect(&paths, true);

    assert!(leaks.is_empty(), "pipeline.rs module is not a leak");
}

#[test]
fn test_no_false_positive_for_absolute_vault_path() {
    let paths =
        vec!["C:/CODE/AIDP/Pipelines/ai-dev-pipeline-v7/loc-46/implement/file.md".to_string()];
    let leaks = detect(&paths, true);

    assert!(leaks.is_empty(), "absolute vault paths are not repo leaks");
}

#[test]
fn test_describe_single_leak() {
    let leaks = vec![VaultLeak {
        path: "Pipelines/test.md".to_string(),
        kind: LeakKind::RunArtifact,
        reason: "test".to_string(),
    }];

    let summary = describe(&leaks);
    assert!(summary.contains("1 artefact"));
    assert!(summary.contains("Pipelines/test.md"));
}

#[test]
fn test_describe_multiple_leaks() {
    let leaks = vec![
        VaultLeak {
            path: "Pipelines/a.md".to_string(),
            kind: LeakKind::RunArtifact,
            reason: "test".to_string(),
        },
        VaultLeak {
            path: "Pipelines/b.md".to_string(),
            kind: LeakKind::RunArtifact,
            reason: "test".to_string(),
        },
        VaultLeak {
            path: "Knowledge/c.md".to_string(),
            kind: LeakKind::KnowledgeNote,
            reason: "test".to_string(),
        },
    ];

    let summary = describe(&leaks);
    assert!(summary.contains("3 artefacts"));
}
