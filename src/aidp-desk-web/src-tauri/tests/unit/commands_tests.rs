use std::collections::BTreeSet;

const MAIN: &str = include_str!("../../src/main.rs");
const BUILD: &str = include_str!("../../build.rs");
const CAPABILITY: &str = include_str!("../../capabilities/default.json");

/// The comma-separated entries of the list opened by `start`.
fn entries<'a>(source: &'a str, start: &str) -> impl Iterator<Item = &'a str> {
    let (_, rest) = source.split_once(start).expect("list start");
    let (list, _) = rest.split_once(']').expect("list end");
    list.split(',')
        .map(str::trim)
        .filter(|item| !item.is_empty())
}

#[test]
fn every_command_of_the_handler_is_declared_and_allowed() {
    let handled: BTreeSet<String> = entries(MAIN, "generate_handler![")
        .map(|path| path.rsplit("::").next().unwrap_or(path).to_string())
        .collect();
    let declared: BTreeSet<String> = entries(BUILD, "COMMANDS: &[&str] = &[")
        .map(|name| name.trim_matches('"').to_string())
        .collect();
    let capability: serde_json::Value = serde_json::from_str(CAPABILITY).expect("capability");
    let allowed: BTreeSet<String> = capability["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .filter_map(|permission| permission.as_str()?.strip_prefix("allow-"))
        .map(|name| name.replace('-', "_"))
        .collect();
    assert_eq!(declared, handled);
    assert_eq!(allowed, handled);
}

#[test]
fn a_drop_target_reaches_studio_as_the_same_string() {
    use super::DropTarget;
    let sent = [
        DropTarget::Stay,
        DropTarget::Window("detached-1".to_string()),
        DropTarget::New,
    ];
    assert_eq!(
        serde_json::to_string(&sent).unwrap(),
        r#"["-","detached-1",""]"#
    );
}
