use super::*;

#[test]
fn shared_members_over_all_members() {
    assert_eq!(jaccard(1, 2, 1), 0.5);
    assert_eq!(jaccard(0, 3, 0), 0.0);
    assert_eq!(jaccard(0, 0, 0), 0.0);
}
