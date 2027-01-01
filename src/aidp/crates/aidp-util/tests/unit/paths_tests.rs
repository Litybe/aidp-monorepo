use std::path::Path;

use super::hermes_homes;

#[test]
fn hermes_home_set_is_the_only_hermes_folder() {
    let homes = hermes_homes(|name| match name {
        "HERMES_HOME" => Some("custom".into()),
        "LOCALAPPDATA" => Some("appdata".into()),
        "HOME" => Some("user".into()),
        _ => None,
    });
    assert_eq!(homes, [Path::new("custom")]);
}

#[test]
fn an_empty_hermes_home_leaves_the_default_folders() {
    let homes = hermes_homes(|name| match name {
        "HERMES_HOME" => Some("".into()),
        "LOCALAPPDATA" => Some("appdata".into()),
        "HOME" => Some("user".into()),
        _ => None,
    });
    assert_eq!(
        homes,
        [
            Path::new("appdata").join("hermes"),
            Path::new("user").join(".hermes")
        ]
    );
}
