use super::*;

#[test]
fn every_knowledge_route_but_audio_has_the_memory_route_of_the_same_word() {
    for route in [
        aidp_core::models::enums::KnowledgeRoute::Code,
        aidp_core::models::enums::KnowledgeRoute::Art,
        aidp_core::models::enums::KnowledgeRoute::Map,
        aidp_core::models::enums::KnowledgeRoute::Doc,
        aidp_core::models::enums::KnowledgeRoute::Audio,
        aidp_core::models::enums::KnowledgeRoute::Tooling,
    ] {
        assert_eq!(Route::of(route), Route::parse(route.as_str()).ok());
    }
    assert_eq!(
        Route::of(aidp_core::models::enums::KnowledgeRoute::Audio),
        None
    );
}
