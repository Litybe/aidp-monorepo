use super::*;

#[test]
fn transcript_stays_inside_the_live_folder() {
    let base = std::env::temp_dir().join(format!("hcfg-{}", std::process::id()));
    let live = base.join("live");
    std::fs::create_dir_all(&live).unwrap();
    std::fs::write(live.join("a.txt"), "hi").unwrap();
    std::fs::write(base.join("secret.txt"), "no").unwrap();
    assert_eq!(
        read_transcript_in(&live, live.join("a.txt").to_str().unwrap()).as_deref(),
        Some("hi")
    );
    let escape = live.join("..").join("secret.txt");
    assert!(read_transcript_in(&live, escape.to_str().unwrap()).is_none());
    let _ = std::fs::remove_dir_all(&base);
}

const YAML: &str = "model:\n  default: m0\n  provider: anthropic\n  api_key: SECRET-A\nproviders:\n  free:\n    name: free\n    key: SECRET-B\n    models:\n      auto: {}\n      big: {}\ncustom_providers:\n  - name: mine\n    api_key: SECRET-C\n    model: x1\ndelegation:\n  backends:\n    model_map:\n      options:\n        - name: lecture\n          model: auto\n          reasoning_effort: low\n";

#[test]
fn catalog_lists_providers_and_models_without_secrets() {
    let ids: Vec<String> = parse_catalog(YAML).iter().map(CatalogEntry::id).collect();
    assert_eq!(ids, ["free:auto", "free:big", "mine:x1", "anthropic:m0"]);
    assert!(!ids.join(" ").contains("SECRET"));
}

#[test]
fn model_map_resolves_model_and_effort() {
    let map = parse_model_map(YAML);
    assert_eq!(map[0].name, "lecture");
    assert_eq!(map[0].model.as_deref(), Some("auto"));
    assert_eq!(map[0].effort.as_deref(), Some("low"));
    assert!(parse_default_map_option(YAML).is_none());
    assert_eq!(
        parse_default_map_option(
            "delegation:\n  backends:\n    model_map:\n      default: lecture\n"
        )
        .as_deref(),
        Some("lecture")
    );
}

#[test]
fn mcp_variables_are_the_known_ones_of_the_servers() {
    let yaml = "model:\n  api_key: ${OTHER}\nmcp_servers:\n  art:\n    headers:\n      Authorization: Bearer ${KEY}\n  local:\n    args: ['${ROOT:-.}', '${UNSET}', '${broken']\n";
    let lookup = |name: &str| (name != "UNSET").then(|| format!("value of {name}"));

    let found = mcp_variables(yaml, &lookup);

    let expected = ["KEY", "ROOT"].map(|name| (name.to_string(), format!("value of {name}")));
    assert_eq!(found, BTreeMap::from(expected));
    assert!(mcp_variables(": [", &lookup).is_empty());
}

#[test]
fn broken_yaml_gives_nothing() {
    assert!(parse_catalog(": [").is_empty());
}
