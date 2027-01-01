use super::*;

#[test]
fn pr_url_number_is_parsed() {
    let number = |text| pr_reference(text).map(|(_, number)| number);
    assert_eq!(number("https://github.com/a/b/pull/42"), Some(42));
    assert_eq!(number("https://github.com/a/b/pull/x"), None);
}

#[test]
fn a_url_ending_after_the_number_still_names_it() {
    for url in [
        "https://github.com/acme/app/pull/12",
        " https://github.com/acme/app/pull/12/ ",
        "https://github.com/acme/app/pull/12/files",
    ] {
        assert_eq!(
            pr_reference(url),
            Some((RepoSlug::parse("acme/app"), 12)),
            "{url}"
        );
    }
}

#[test]
fn only_a_github_url_names_its_repository() {
    assert_eq!(
        pr_reference("https://git.acme.io/a/b/pull/3"),
        Some((None, 3))
    );
    assert_eq!(pr_reference("#7"), Some((None, 7)));
    for text in ["", "7", "#x", "SVC-1"] {
        assert_eq!(pr_reference(text), None, "{text}");
    }
}
