use super::*;

#[test]
fn a_header_gives_both_ranges_with_or_without_counts() {
    assert_eq!(ranges("@@ -1,2 +3,4 @@ fn a() {"), Some(("1,2", "3,4")));
    assert_eq!(ranges("@@ -1 +3 @@"), Some(("1", "3")));
    assert_eq!(ranges("@@ -1,2 +3,4"), Some(("1,2", "3,4")));
    for line in [
        "",
        "@@ +3 @@",
        "@@ -1,2 @@",
        "@@@ -1 -1 +1 @@@",
        " @@ -1 +1 @@",
    ] {
        assert_eq!(ranges(line), None, "{line}");
    }
    assert_eq!(range_start::<u32>("3,4"), Some(3));
    assert_eq!(range_start::<u32>("x,4"), None);
    assert_eq!(new_start::<u32>("@@@ -1 -1 +7,2 @@@"), Some(7));
    assert_eq!(new_start::<u32>("@@ -1 @@"), None);
}
