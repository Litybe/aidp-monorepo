use super::*;
use crate::config::{compile_rules, Routing, RoutingDefaults};
use crate::models::rule::Rule;
use std::collections::BTreeMap;

fn facts() -> RouteFacts {
    RouteFacts {
        key: "PIXEL-1".to_string(),
        summary: "Cheat alert on lambda pipeline".to_string(),
        issuetype: Some("Bug".to_string()),
        labels: vec!["aidp-viewer".to_string()],
        components: vec!["cheat-alerts-service".to_string()],
        epic: Some("PIXEL-5000".to_string()),
        body: String::new(),
    }
}

fn routing_with_rules(rules: Vec<Rule>) -> Routing {
    Routing {
        defaults: RoutingDefaults::default(),
        rules,
        repos: BTreeMap::new(),
    }
}

#[test]
fn first_matching_rule_wins() {
    let rules = vec![
        Rule {
            r#match: RuleCriteria {
                component: Some("cheat-alerts-service".to_string()),
                ..Default::default()
            },
            service: "cheat-alerts-service".to_string(),
        },
        Rule {
            r#match: RuleCriteria {
                label: Some("aidp-viewer".to_string()),
                ..Default::default()
            },
            service: "aidp-viewer".to_string(),
        },
    ];
    let routing = routing_with_rules(rules);

    let route = route(&facts(), &routing).expect("a rule matches");

    assert_eq!(route.service, "cheat-alerts-service");
}

#[test]
fn and_semantics_require_every_criterion() {
    let rules = vec![Rule {
        r#match: RuleCriteria {
            component: Some("cheat-alerts-service".to_string()),
            label: Some("does-not-exist".to_string()),
            ..Default::default()
        },
        service: "cheat-alerts-service".to_string(),
    }];
    let routing = routing_with_rules(rules);

    assert_eq!(route(&facts(), &routing), None);
}

#[test]
fn key_prefix_matches_only_with_the_dash_boundary() {
    let rule = |prefix: &str| Rule {
        r#match: RuleCriteria {
            key_prefix: Some(prefix.to_string()),
            ..Default::default()
        },
        service: "svc".to_string(),
    };

    let matching = routing_with_rules(vec![rule("PIXEL")]);
    assert!(route(&facts(), &matching).is_some());

    let mut other_facts = facts();
    other_facts.key = "PIXELX-1".to_string();
    let non_matching = routing_with_rules(vec![rule("PIXEL")]);
    assert_eq!(route(&other_facts, &non_matching), None);
}

#[test]
fn service_absent_from_repos_still_routes_with_no_template() {
    let rules = vec![Rule {
        r#match: RuleCriteria {
            component: Some("cheat-alerts-service".to_string()),
            ..Default::default()
        },
        service: "unlisted-service".to_string(),
    }];
    let routing = routing_with_rules(rules);

    let route = route(&facts(), &routing).expect("rule matches");

    assert_eq!(
        route,
        Route {
            service: "unlisted-service".to_string(),
            template: None,
            track: None,
            flow: None,
            route: "unlisted-service".to_string(),
        }
    );
}

#[test]
fn invalid_summary_regex_is_dropped_others_survive() {
    let raw: serde_yaml::Value = serde_yaml::from_str(
        r#"
- match: { summary_regex: "(" }
  service: broken
- match: { component: cheat-alerts-service }
  service: cheat-alerts-service
"#,
    )
    .unwrap();

    let rules = compile_rules(Some(&raw));

    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].service, "cheat-alerts-service");
}

#[test]
fn defaults_track_fills_in_when_repo_entry_has_none() {
    use crate::config::RepoRoute;

    let mut repos = BTreeMap::new();
    repos.insert(
        "cheat-alerts-service".to_string(),
        RepoRoute {
            template: Some("dev-csharp".to_string()),
            track: None,
            flow: None,
            route: None,
            test_flow: None,
        },
    );
    let routing = Routing {
        defaults: RoutingDefaults {
            track: Some(crate::models::track::Track::Standard),
        },
        rules: vec![Rule {
            r#match: RuleCriteria {
                component: Some("cheat-alerts-service".to_string()),
                ..Default::default()
            },
            service: "cheat-alerts-service".to_string(),
        }],
        repos,
    };

    let route = route(&facts(), &routing).expect("rule matches");

    assert_eq!(route.template, Some("dev-csharp".to_string()));
    assert_eq!(route.track, Some(crate::models::track::Track::Standard));
}

#[test]
fn empty_match_never_matches() {
    let rules = vec![Rule {
        r#match: RuleCriteria::default(),
        service: "should-not-win".to_string(),
    }];
    let routing = routing_with_rules(rules);

    assert_eq!(route(&facts(), &routing), None);
}

#[test]
fn a_routing_pattern_is_compiled_once_and_kept() {
    let routing = routing_with_rules(vec![Rule {
        r#match: RuleCriteria {
            keywords: vec!["lambda".to_string()],
            ..Default::default()
        },
        service: "cheat-alerts-service".to_string(),
    }]);
    assert!(route(&facts(), &routing).is_some());
    assert!(route(&facts(), &routing).is_some());
    assert!(aidp_util::sync::lock(&COMPILED).contains_key(r"(?i)\blambda\b"));
}
