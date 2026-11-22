//! `aidp rag index` chunks with the vault's `memory` settings, as the daemon does.

use crate::common::*;

const SMALL_CHUNK_CONFIG: &str = "memory:\n  markdown_max_chars: 200\n";
const NOTE_PATH: &str = "game/Docs/long.md";
const PARAGRAPH: &str =
    "Le coyote window laisse sauter apres avoir quitte le bord de la plateforme.\n\n";
const PARAGRAPHS: usize = 40;

fn chunks_after_index(config: Option<&str>) -> u64 {
    let ws = workspace();
    let project = ws.child("game");
    std::fs::create_dir_all(&project).unwrap();
    let note = ws.child(NOTE_PATH);
    std::fs::create_dir_all(note.parent().unwrap()).unwrap();
    std::fs::write(&note, format!("# Long\n\n{}", PARAGRAPH.repeat(PARAGRAPHS))).unwrap();
    if let Some(config) = config {
        let file = {
            drop(ticket_store(&ws));
            aidp_tickets::config::config_file(&ws.child("vault")).unwrap()
        };
        std::fs::write(file, config).unwrap();
    }
    let output = aidp(&ws)
        .args(["rag", "index", "--project"])
        .arg(&project)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    report["chunks"].as_u64().unwrap()
}

/// Without the settings being applied, both runs chunk with the default size and the counts are equal.
#[test]
fn rag_index_chunks_with_the_vault_markdown_max_chars() {
    let default_chunks = chunks_after_index(None);
    let small_chunks = chunks_after_index(Some(SMALL_CHUNK_CONFIG));
    assert!(default_chunks >= 1);
    assert!(
        small_chunks > default_chunks,
        "{small_chunks} vs {default_chunks}"
    );
}
