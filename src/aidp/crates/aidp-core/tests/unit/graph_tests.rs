use super::*;

#[test]
fn layers_keep_index_order_and_wait_for_every_dependency() {
    let deps = vec![vec![2], vec![], vec![], vec![0, 1]];
    assert_eq!(layers(&deps), Ok(vec![vec![1, 2], vec![0], vec![3]]));
    assert_eq!(layers(&[]), Ok(Vec::new()));
}

#[test]
fn a_cycle_or_an_outside_dependency_leaves_its_dependents_stuck() {
    let deps = vec![vec![1], vec![0], vec![], vec![9], vec![3]];
    assert_eq!(
        layers(&deps),
        Err(CycleError {
            stuck: vec![0, 1, 3, 4]
        })
    );
}
