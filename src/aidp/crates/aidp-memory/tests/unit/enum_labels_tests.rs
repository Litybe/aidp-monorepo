use crate::error::MemoryError;
use crate::models::enums::{
    chunk_kind::ChunkKind, domain::Domain, graph_action::GraphAction,
    graph_edge_kind::GraphEdgeKind, graph_source_kind::GraphSourceKind, memory_kind::MemoryKind,
    memory_status::MemoryStatus, model_state::ModelState, note_status::NoteStatus,
    proposal_action::ProposalAction, proposal_outcome::ProposalOutcome,
    proposal_scope::ProposalScope, ref_type::RefType, route::Route, source::Source, via::Via,
};

#[test]
fn stored_spellings_are_frozen() {
    assert_eq!(
        ChunkKind::LABELS,
        ["section", "type", "members", "method", "text"]
    );
    assert_eq!(GraphSourceKind::LABELS, ["scip", "graphify"]);
    assert_eq!(Via::LABELS, ["bm25", "graph", "vector", "hybrid"]);
    assert_eq!(
        Domain::LABELS,
        [
            "game-design",
            "lore",
            "mechanics",
            "rooms",
            "unity",
            "csharp",
            "pixel-art",
            "pixel-animation",
            "level-design",
            "tooling",
        ]
    );
    assert_eq!(
        GraphAction::LABELS,
        ["callers", "callees", "impact", "path", "symbol"]
    );
    assert_eq!(
        GraphEdgeKind::LABELS,
        ["calls", "references", "implements", "inherits", "defines"]
    );
    assert_eq!(
        MemoryKind::LABELS,
        [
            "decision",
            "convention",
            "lesson",
            "gotcha",
            "preference",
            "fact",
            "incident"
        ]
    );
    assert_eq!(
        MemoryStatus::LABELS,
        ["proposed", "active", "stale", "archived", "superseded"]
    );
    assert_eq!(
        ModelState::LABELS,
        ["stopped", "loading", "running", "error"]
    );
    assert_eq!(NoteStatus::LABELS, ["active", "proposed", "superseded"]);
    assert_eq!(ProposalAction::LABELS, ["add", "update", "supersede"]);
    assert_eq!(
        ProposalOutcome::LABELS,
        ["added", "merged", "inboxed", "updated", "superseded"]
    );
    assert_eq!(ProposalScope::LABELS, ["global", "project"]);
    assert_eq!(RefType::LABELS, ["issue", "pr", "run", "session"]);
    assert_eq!(Route::LABELS, ["code", "art", "map", "doc", "tooling"]);
    assert_eq!(
        Source::LABELS,
        ["bible", "doc", "code", "ticket", "knowledge", "memory"]
    );
}

#[test]
fn an_unknown_spelling_is_a_typed_error_with_the_same_text() {
    let error = Route::parse("audio").unwrap_err();
    assert_eq!(
        error.to_string(),
        "unknown route `audio`; expected one of: code, art, map, doc, tooling"
    );
    assert!(std::error::Error::source(&error).is_none());
    assert!(matches!(
        error,
        MemoryError::UnknownVariant(unknown) if unknown.label == "route" && unknown.value == "audio"
    ));
}
