use super::*;

#[test]
fn every_knowledge_route_but_audio_has_the_memory_route_of_the_same_word() {
    for route in [
        KnowledgeRoute::Code,
        KnowledgeRoute::Art,
        KnowledgeRoute::Map,
        KnowledgeRoute::Doc,
        KnowledgeRoute::Audio,
        KnowledgeRoute::Tooling,
    ] {
        assert_eq!(Route::of(route), Route::parse(route.as_str()).ok());
    }
    assert_eq!(Route::of(KnowledgeRoute::Audio), None);
}
