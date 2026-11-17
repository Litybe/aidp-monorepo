use super::*;
use crate::models::enums::NoteKind;

const GENERATED: &str = include_str!("../fixtures/legacy_archive/generated_note.md");
const FLOW_NOTE_TEXT: &str = include_str!("../fixtures/legacy_archive/flow_note.md");
const KIND_PLACEHOLDER: &str = "KIND";

fn generated(kind: &str) -> String {
    GENERATED.replace(KIND_PLACEHOLDER, kind)
}

#[test]
fn a_note_in_its_generator_slot_with_marker_and_footer_is_recognised() {
    assert_eq!(
        recognise("_Pipelines.md", "Pipelines", 0, &generated("dashboard")),
        Some(NoteKind::Dashboard)
    );
    assert_eq!(
        recognise("_game.md", "game", 1, &generated("repo")),
        Some(NoteKind::Repo)
    );
    assert_eq!(
        recognise("_GH-1.md", "GH-1", 2, &generated("feature")),
        Some(NoteKind::Feature)
    );
    assert_eq!(
        recognise("_run-1.md", "run-1", 3, &generated("run")),
        Some(NoteKind::Run)
    );
    assert_eq!(
        recognise("_dev.md", "dev", 4, &generated("stage")),
        Some(NoteKind::Stage)
    );
    assert_eq!(
        recognise("_flow.md", "GH-1", 2, FLOW_NOTE_TEXT),
        Some(NoteKind::Flow)
    );
}

#[test]
fn an_edited_or_misplaced_note_is_not_recognised() {
    let edited = format!("{}\nMy own remark.\n", generated("run"));
    assert_eq!(recognise("_run-1.md", "run-1", 3, &edited), None);
    assert_eq!(recognise("_other.md", "run-1", 3, &generated("run")), None);
    assert_eq!(recognise("_game.md", "game", 3, &generated("repo")), None);
    assert_eq!(
        recognise("_Pipelines.md", "game", 1, &generated("dashboard")),
        None
    );
}

#[test]
fn a_knowledge_note_or_a_plain_document_is_never_recognised() {
    assert_eq!(
        recognise(
            "_Features.md",
            "Features",
            4,
            &generated("knowledge-features")
        ),
        None
    );
    assert_eq!(
        recognise("_notes.md", "notes", 3, "# My notes\n\nText\n"),
        None
    );
    let no_kind = generated("run").replace("aidp: run\n", "");
    assert_eq!(recognise("_run-1.md", "run-1", 3, &no_kind), None);
}

#[test]
fn a_flow_note_without_its_tag_or_heading_is_not_recognised() {
    let untagged = FLOW_NOTE_TEXT.replace("tags: [aidp/flow]\n", "");
    assert_eq!(recognise("_flow.md", "GH-1", 2, &untagged), None);
    let no_heading = FLOW_NOTE_TEXT.replace("# Flow GH-1", "# Notes");
    assert_eq!(recognise("_flow.md", "GH-1", 2, &no_heading), None);
}
