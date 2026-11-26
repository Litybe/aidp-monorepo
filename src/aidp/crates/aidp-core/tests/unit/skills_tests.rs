use super::*;
use crate::models::constants::skill_rules::RUST_DEV_SKILL;

const UNRESOLVED_PIPE: &str = include_str!("../fixtures/skills/unresolved.yaml");
const GRAPHIFY_PIPE: &str = include_str!("../fixtures/skills/graphify.yaml");
const PRESENT_SKILL: &str = "present";
const BY_MAP_SKILL: &str = "by-map";
const A_SKILL: &str = "a";
const PLAIN_STAGE: &str = "plain";
const ROUTED_STAGE: &str = "routed";
const INNER_STAGE: &str = "inner";

/// A fresh, empty directory unique to this test process.
fn tmp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("aidp-skills-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Every declared skill missing from the search root is named with its
/// stage: plain lists, both `skills_by` buckets and loop bodies alike.
#[test]
fn unresolved_names_every_missing_skill_with_its_stage() {
    let root = tmp_dir("unresolved");
    std::fs::create_dir_all(root.join(PRESENT_SKILL)).unwrap();
    std::fs::write(root.join(PRESENT_SKILL).join("SKILL.md"), "").unwrap();
    let pipe: Pipeline = serde_yaml::from_str(UNRESOLVED_PIPE).unwrap();

    let missing = unresolved(&pipe, &[root.as_path()]);
    let _ = std::fs::remove_dir_all(&root);

    let pairs: Vec<(&str, &str)> = missing
        .iter()
        .map(|u| (u.stage.as_str(), u.skill.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![
            (PLAIN_STAGE, "ghost"),
            (ROUTED_STAGE, BY_MAP_SKILL),
            (ROUTED_STAGE, "by-default"),
            (INNER_STAGE, "deep-ghost"),
        ]
    );
}

fn graphify_pipe() -> Pipeline {
    serde_yaml::from_str(GRAPHIFY_PIPE).unwrap()
}

/// Without a graph the skill leaves every list at every depth, one warning per stage.
#[test]
fn without_graph_removes_the_skill_everywhere_and_warns_per_stage() {
    let pipe = graphify_pipe();
    let (filtered, warnings) = without_unavailable(&pipe, false);

    assert!(matches!(filtered, Cow::Owned(_)));
    assert_eq!(filtered.stages[0].skills, vec![RUST_DEV_SKILL.to_string()]);
    let by = filtered.stages[1].skills_by.as_ref().unwrap();
    assert_eq!(by.map[A_SKILL], vec![BY_MAP_SKILL.to_string()]);
    assert!(by.default.is_empty());
    assert!(filtered.stages[2].body[0].skills.is_empty());
    assert_eq!(warnings.len(), 3);
    for (warning, stage) in warnings
        .iter()
        .zip([PLAIN_STAGE, ROUTED_STAGE, INNER_STAGE])
    {
        assert!(
            warning.starts_with(SKILL_DROPPED_WARNING_PREFIX),
            "{warning}"
        );
        assert!(warning.ends_with(stage), "{warning}");
    }
}

/// With a graph the pipeline is borrowed untouched and nothing is reported.
#[test]
fn with_graph_borrows_the_pipeline_unchanged() {
    let pipe = graphify_pipe();
    let (kept, warnings) = without_unavailable(&pipe, true);

    assert!(matches!(kept, Cow::Borrowed(_)));
    assert_eq!(kept.stages[0].skills[0], GRAPHIFY_CONTEXT_SKILL);
    assert!(warnings.is_empty());
}

const SHIPPED_SKILL: &str = "shipped";
const SKILL_FILE: &str = "SKILL.md";

fn write_skill(root: &Path, name: &str) -> PathBuf {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(SKILL_FILE);
    std::fs::write(&file, "").unwrap();
    file
}

/// A skill shipped under the skill root resolves, and the user's own copy wins over it.
#[test]
fn a_shipped_skill_resolves_and_the_user_copy_replaces_it() {
    let home = tmp_dir("search-home");
    let skill_root = tmp_dir("search-root");
    let shipped = write_skill(&skill_root.join(BUNDLED_SKILLS_DIR), SHIPPED_SKILL);
    let paths = search_paths(Some(home.as_path()), Some(skill_root.as_path()));
    let roots: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();

    assert_eq!(
        paths,
        vec![
            home.join(USER_SKILLS_DIR),
            skill_root.join(BUNDLED_SKILLS_DIR)
        ]
    );
    assert_eq!(resolve(SHIPPED_SKILL, &roots), Some(shipped));

    let own = write_skill(&home.join(USER_SKILLS_DIR), SHIPPED_SKILL);
    let resolved = resolve(SHIPPED_SKILL, &roots);
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&skill_root);
    assert_eq!(resolved, Some(own));
}

/// Without a home or a skill root, that source is simply absent.
#[test]
fn a_missing_home_or_skill_root_is_left_out_of_the_search() {
    let root = PathBuf::from("root");
    assert!(search_paths(None, None).is_empty());
    assert_eq!(
        search_paths(None, Some(root.as_path())),
        vec![root.join(BUNDLED_SKILLS_DIR)]
    );
}
