use super::*;

#[test]
fn every_text_gets_the_same_vector_of_the_asked_dimension() {
    let embedder = FakeEmbedder { dim: 3 };

    assert_eq!(embedder.model_id(), "fake-model");
    assert_eq!(embedder.dim(), 3);
    assert_eq!(
        embedder.embed(&["a", ""]).unwrap(),
        [[1.0, 1.0, 1.0], [1.0, 1.0, 1.0]]
    );
    assert!(embedder.embed(&[]).unwrap().is_empty());
}
