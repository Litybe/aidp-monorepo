//! The real skill as a whole: its flows, its health for the installed binary, and the rules its
//! templates must follow.

use aidp_e2e::{describe, flows, skill_root, templates, Sandbox};
use serde_json::Value;
use serde_yaml::Value as Yaml;

const KEY_STAGES: &str = "stages";
const KEY_BODY: &str = "body";
const KEY_NAME: &str = "name";
const KEY_AGENT: &str = "agent";
const KEY_SKILLS: &str = "skills";
const KEY_SKILLS_BY: &str = "skills_by";
const KEY_MAP: &str = "map";
const KEY_DEFAULT: &str = "default";
const KEY_PLAN_TASKS: &str = "plan_tasks";
const KEY_SKILLS_BY_KIND: &str = "skills_by_kind";
const PLANNER: &str = "planner";
/// Skills that carry no rule for a stage deliverable, and the agent role they are banned on
/// (`None`: every stage).
const OFF_TOPIC_SKILLS: &[(&str, Option<&str>)] = &[
    ("creating-skills", None),
    ("rust-dev-aidp", Some(PLANNER)),
    ("csharp-dev-aidp", Some(PLANNER)),
    ("lambda-ts-dev-aidp", Some(PLANNER)),
    ("rust-testing-aidp", Some(PLANNER)),
    ("feature-testing-aidp", Some(PLANNER)),
];
const SKILL_CHECKS: &[&str] = &["skill_root", "skill_compat", "templates", "agents"];
const KEY_CHECKS: &str = "checks";
const KEY_CHECK_NAME: &str = "name";
const KEY_CHECK_OK: &str = "ok";

#[test]
fn every_flow_definition_validates() {
    let all = flows();
    assert!(!all.is_empty(), "no flow under {}", skill_root().display());
    let sandbox = Sandbox::new();
    for (id, path) in all {
        let output = sandbox
            .aidp()
            .args(["flow", "validate"])
            .arg(&path)
            .output()
            .expect("run aidp flow validate");
        assert!(output.status.success(), "flow {id}\n{}", describe(&output));
    }
}

#[test]
fn doctor_finds_the_skill_templates_and_agents() {
    let output = Sandbox::new()
        .aidp()
        .args(["doctor", "--format", "json-compact"])
        .output()
        .expect("run aidp doctor");
    let report: Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("doctor prints JSON\n{}", describe(&output)));
    let checks = report[KEY_CHECKS].as_array().expect("doctor lists its checks");
    for name in SKILL_CHECKS {
        let check = checks
            .iter()
            .find(|check| check[KEY_CHECK_NAME] == *name)
            .unwrap_or_else(|| panic!("doctor has no `{name}` check\n{}", describe(&output)));
        assert_eq!(check[KEY_CHECK_OK], true, "doctor `{name}`: {check}");
    }
}

fn stages(node: &Yaml) -> Vec<&Yaml> {
    let mut found = Vec::new();
    for key in [KEY_STAGES, KEY_BODY] {
        for stage in node.get(key).and_then(Yaml::as_sequence).into_iter().flatten() {
            found.push(stage);
            found.extend(stages(stage));
        }
    }
    found
}

fn strings(node: Option<&Yaml>) -> Vec<String> {
    node.and_then(Yaml::as_sequence)
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_string))
        .collect()
}

fn declared_skills(stage: &Yaml) -> Vec<String> {
    let mut skills = strings(stage.get(KEY_SKILLS));
    if let Some(skills_by) = stage.get(KEY_SKILLS_BY) {
        skills.extend(strings(skills_by.get(KEY_DEFAULT)));
        for bucket in skills_by.get(KEY_MAP).and_then(Yaml::as_mapping).into_iter().flatten() {
            skills.extend(strings(Some(bucket.1)));
        }
    }
    let by_kind = stage.get(KEY_PLAN_TASKS).and_then(|tasks| tasks.get(KEY_SKILLS_BY_KIND));
    for bucket in by_kind.and_then(Yaml::as_mapping).into_iter().flatten() {
        skills.extend(strings(Some(bucket.1)));
    }
    skills
}

#[test]
fn no_template_declares_an_off_topic_skill() {
    let mut offenders = Vec::new();
    for (id, path) in templates() {
        let template: Yaml = serde_yaml::from_str(&std::fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|error| panic!("{id} is not YAML: {error}"));
        for stage in stages(&template) {
            let agent = stage.get(KEY_AGENT).and_then(Yaml::as_str).unwrap_or_default();
            let name = stage.get(KEY_NAME).and_then(Yaml::as_str).unwrap_or_default();
            for skill in declared_skills(stage) {
                let banned = OFF_TOPIC_SKILLS.iter().any(|(denied, role)| {
                    *denied == skill && role.is_none_or(|role| agent.contains(role))
                });
                if banned {
                    offenders.push(format!("{id}: stage `{name}` declares off-topic skill `{skill}`"));
                }
            }
        }
    }
    assert!(offenders.is_empty(), "{}", offenders.join("\n"));
}
