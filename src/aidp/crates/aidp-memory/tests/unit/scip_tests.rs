use super::*;
use crate::test_support::*;

fn node<'a>(graph: &'a CodeGraphData, id: &str) -> &'a CodeNode {
    graph.nodes.iter().find(|node| node.id == id).unwrap()
}

#[test]
fn nodes_carry_names_kinds_one_based_spans_and_signatures() {
    let graph = decode(&scip_index()).unwrap();
    assert_eq!(graph.nodes.len(), 7);
    let jump = node(&graph, SCIP_JUMP);
    assert_eq!((jump.name.as_str(), jump.kind.as_str()), ("Jump", "method"));
    assert_eq!(jump.file_path, "Assets/Scripts/Player.cs");
    assert_eq!((jump.start_line, jump.end_line), (9, 13));
    assert_eq!(jump.signature, SCIP_SIGNATURE);
    let update = node(&graph, SCIP_UPDATE);
    assert_eq!((update.start_line, update.end_line), (3, 7));
    let health = node(&graph, SCIP_HEALTH);
    assert_eq!((health.start_line, health.end_line), (1, 9));
    assert_eq!(node(&graph, SCIP_DAMAGEABLE).kind, "interface");
}

#[test]
fn edges_come_from_the_smallest_enclosing_definition_and_from_relationships() {
    let graph = decode(&scip_index()).unwrap();
    let mut edges: Vec<(&str, &str, GraphEdgeKind)> = graph
        .edges
        .iter()
        .map(|edge| (edge.source_id.as_str(), edge.target_id.as_str(), edge.kind))
        .collect();
    edges.sort_by_key(|edge| (edge.0, edge.1));
    let mut expected = vec![
        (SCIP_UPDATE, SCIP_JUMP, GraphEdgeKind::References),
        (SCIP_JUMP, SCIP_APPLY, GraphEdgeKind::References),
        (SCIP_PLAYER, SCIP_ACTOR, GraphEdgeKind::Inherits),
        (SCIP_HEALTH, SCIP_DAMAGEABLE, GraphEdgeKind::Implements),
    ];
    expected.sort_by_key(|edge| (edge.0, edge.1));
    assert_eq!(edges, expected);
}

#[test]
fn descriptor_names_cover_methods_types_and_quoted_names() {
    assert_eq!(descriptor_name(SCIP_APPLY), "ApplyDamage");
    assert_eq!(descriptor_name(SCIP_PLAYER), "Player");
    assert_eq!(descriptor_name("a b c d ns/`my.file`/"), "my.file");
    assert_eq!(descriptor_name("a b c d ns/value."), "value");
}

#[test]
fn a_truncated_index_is_invalid() {
    let mut bytes = scip_index();
    bytes.pop();
    assert!(matches!(decode(&bytes), Err(MemoryError::Invalid(_))));
}
