use super::*;

#[test]
fn only_a_plain_owner_name_is_a_slug() {
    let slug = RepoSlug::parse("acme/app.web_1-x").unwrap();
    assert_eq!((slug.owner(), slug.name()), ("acme", "app.web_1-x"));
    assert_eq!(slug.to_string(), "acme/app.web_1-x");
    for value in [
        "",
        "acme",
        "acme/",
        "/app",
        "a/b/c",
        "ac me/app",
        "a/b?c",
        "a/é",
    ] {
        assert_eq!(RepoSlug::parse(value), None, "{value}");
    }
}

#[test]
fn a_remote_url_names_its_last_two_segments() {
    for url in [
        "https://github.com/acme/app.git",
        "git@github.com:acme/app",
        " ssh://git@github.com/acme/app.git\n",
    ] {
        assert_eq!(
            RepoSlug::from_remote_url(url),
            RepoSlug::parse("acme/app"),
            "{url}"
        );
    }
    for url in ["app", "https://github.com/acme/app/", "/app"] {
        assert_eq!(RepoSlug::from_remote_url(url), None, "{url}");
    }
}
