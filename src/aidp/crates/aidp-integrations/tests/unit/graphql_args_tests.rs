use super::*;

#[test]
fn the_document_is_followed_by_its_variables() {
    let args = GraphqlArgs::new("query{viewer{login}}")
        .paginated()
        .string("owner", "o")
        .typed("number", 7)
        .into_vec();
    assert_eq!(
        args,
        [
            "api",
            "graphql",
            "-f",
            "query=query{viewer{login}}",
            "--paginate",
            "--slurp",
            "-f",
            "owner=o",
            "-F",
            "number=7",
        ]
    );
}
