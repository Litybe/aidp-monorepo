use super::*;

#[test]
fn an_unknown_or_absent_scope_reads_as_uncommitted() {
    for (query, scope) in [
        ("branch", DiffScope::Branch),
        ("last", DiffScope::Last),
        ("", DiffScope::Uncommitted),
        ("Branch", DiffScope::Uncommitted),
        ("uncommitted", DiffScope::Uncommitted),
    ] {
        assert_eq!(DiffScope::from_query(query), scope, "{query}");
    }
}
