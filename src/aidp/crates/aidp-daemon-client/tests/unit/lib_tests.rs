use super::*;

#[test]
fn auth_header_value_empty_is_none() {
    assert_eq!(bearer(""), None);
}

#[test]
fn auth_header_value_whitespace_is_none() {
    assert_eq!(bearer("  "), None);
}

#[test]
fn auth_header_value_nonempty_is_bearer() {
    assert_eq!(bearer("abc"), Some("Bearer abc".to_string()));
}

#[test]
fn base_defaults_to_loopback() {
    assert_eq!(resolve_url(None, None), "http://127.0.0.1:3001");
}

#[test]
fn an_empty_explicit_url_falls_back_to_the_environment() {
    assert_eq!(
        resolve_url(Some(""), Some("http://host:9/")),
        "http://host:9"
    );
    assert_eq!(resolve_url(Some(""), Some("")), "http://127.0.0.1:3001");
    assert_eq!(
        resolve_url(Some("http://flag:1/"), Some("http://host:9")),
        "http://flag:1"
    );
}

#[test]
fn a_loopback_url_names_the_port_and_the_route() {
    assert_eq!(
        loopback_url(4200, HEALTH_PATH),
        "http://127.0.0.1:4200/api/health"
    );
}
