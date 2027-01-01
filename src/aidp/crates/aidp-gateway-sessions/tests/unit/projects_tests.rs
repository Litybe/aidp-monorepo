use super::Projects;
use aidp_testkit::temp_workspace::TempWorkspace;
use std::path::PathBuf;

const GIT_DIR: &str = ".git";
const CODE_DIR: &str = "code";
const RUN_STATE_TEMPLATE: &str = include_str!("../fixtures/projects/run_state.json");
const WORKSPACE_PLACEHOLDER: &str = "WORKSPACE_ROOT";
const RUN_DIR_PLACEHOLDER: &str = "RUN_DIR";
const VAULT_DIR: &str = "vault";
const PIPELINES_DIR: &str = "Pipelines";
const VAULT_REPO: &str = "gamma";
const TICKET_KEY: &str = "LOC-1";
const RUN_ID: &str = "r1";
/// The Windows path separator, replaced by `/` so a path stays a valid JSON string.
const WINDOWS_SEPARATOR: char = '\\';
const STATE_DIR: &str = "state";
const ALPHA: &str = "alpha";
const BETA: &str = "beta";
const PLAIN_DIR: &str = "not-a-repo";

fn repo(root: &TempWorkspace, name: &str) -> PathBuf {
    let path = root.child(&format!("{CODE_DIR}/{name}"));
    std::fs::create_dir_all(path.join(GIT_DIR)).unwrap();
    path
}

#[test]
fn parent_roots_lists_each_checkout_folder_once() {
    let workspace = TempWorkspace::new("projects_parent_roots");
    let projects = Projects::load(&workspace.child(STATE_DIR));
    projects.add(&repo(&workspace, ALPHA).to_string_lossy());
    projects.add(&repo(&workspace, BETA).to_string_lossy());
    assert_eq!(projects.parent_roots(), vec![workspace.child(CODE_DIR)]);
}

#[test]
fn discover_registers_the_sibling_repos_of_a_root() {
    let workspace = TempWorkspace::new("projects_discover");
    let projects = Projects::load(&workspace.child(STATE_DIR));
    projects.add(&repo(&workspace, ALPHA).to_string_lossy());
    repo(&workspace, BETA);
    std::fs::create_dir_all(workspace.child(&format!("{CODE_DIR}/{PLAIN_DIR}"))).unwrap();

    let report = projects.discover(&projects.parent_roots(), None);

    assert_eq!(report.scanned, 2);
    assert_eq!(report.already, 1);
    assert_eq!(report.added.len(), 1);
    assert_eq!(projects.list().len(), 2);
}

/// A vault run of `VAULT_REPO` whose recorded workspace is `workspace`.
fn vault_run(workspace: &TempWorkspace, recorded: &std::path::Path) -> PathBuf {
    let vault = workspace.child(VAULT_DIR);
    let run_dir = vault
        .join(PIPELINES_DIR)
        .join(VAULT_REPO)
        .join(TICKET_KEY)
        .join(RUN_ID);
    std::fs::create_dir_all(&run_dir).unwrap();
    let escape = |path: &std::path::Path| path.to_string_lossy().replace(WINDOWS_SEPARATOR, "/");
    let state = RUN_STATE_TEMPLATE
        .replace(WORKSPACE_PLACEHOLDER, &escape(recorded))
        .replace(RUN_DIR_PLACEHOLDER, &escape(&run_dir));
    aidp_core::run::testing::seed_state_json(&run_dir, &(state)).unwrap();
    vault
}

#[test]
fn discover_never_registers_a_ticket_worktree_as_a_project() {
    let workspace = TempWorkspace::new("projects_discover_worktree");
    let worktree = workspace.child(&format!("{TICKET_KEY}/{}", crate::worktrees::WORKTREE_DIR));
    std::fs::create_dir_all(&worktree).unwrap();
    let vault = vault_run(&workspace, &worktree);
    let projects = Projects::load(&workspace.child(STATE_DIR));

    let report = projects.discover(&[], Some(&vault));

    assert!(report.added.is_empty());
    assert_eq!(report.unresolved, vec![VAULT_REPO.to_string()]);
}

#[test]
fn discover_registers_the_checkout_a_vault_run_recorded() {
    let workspace = TempWorkspace::new("projects_discover_vault");
    let checkout = repo(&workspace, VAULT_REPO);
    let vault = vault_run(&workspace, &checkout);
    let projects = Projects::load(&workspace.child(STATE_DIR));

    let report = projects.discover(&[], Some(&vault));

    assert_eq!(report.added.len(), 1);
}

#[test]
fn test_checkout_is_stored_normalized_persisted_and_clearable() {
    let workspace = TempWorkspace::new("projects_test_checkout");
    let state = workspace.child(STATE_DIR);
    let projects = Projects::load(&state);
    let project = projects.add(&repo(&workspace, ALPHA).to_string_lossy());
    assert_eq!(project.checkout_path(), project.path);

    let clone = workspace.child("clone");
    let raw = format!("{}\\", clone.to_string_lossy());
    let updated = projects
        .set_test_checkout(&project.id, Some(&raw))
        .unwrap()
        .unwrap();
    let stored = updated.test_checkout.clone().unwrap();
    assert!(!stored.contains('\\') && !stored.ends_with('/'));
    assert_eq!(updated.checkout_path(), stored);

    let reloaded = Projects::load(&state).get(ALPHA).unwrap();
    assert_eq!(reloaded.test_checkout.as_deref(), Some(stored.as_str()));

    let cleared = projects
        .set_test_checkout(ALPHA, Some("  "))
        .unwrap()
        .unwrap();
    assert!(cleared.test_checkout.is_none());
    assert_eq!(cleared.checkout_path(), cleared.path);
}

#[test]
fn test_checkout_refuses_a_relative_path_and_ignores_an_unknown_project() {
    let workspace = TempWorkspace::new("projects_test_checkout_refused");
    let projects = Projects::load(&workspace.child(STATE_DIR));
    let project = projects.add(&repo(&workspace, ALPHA).to_string_lossy());
    assert!(projects
        .set_test_checkout(&project.id, Some("relative/dir"))
        .is_err());
    assert!(projects.get(ALPHA).unwrap().test_checkout.is_none());
    assert!(projects
        .set_test_checkout("missing", workspace.child("abs").to_str())
        .unwrap()
        .is_none());
}

#[test]
fn set_path_moves_the_project_and_persists() {
    let workspace = TempWorkspace::new("projects_set_path");
    let state = workspace.child(STATE_DIR);
    let projects = Projects::load(&state);
    let project = projects.add(&repo(&workspace, ALPHA).to_string_lossy());
    let moved = repo(&workspace, BETA);
    let raw = format!("{}\\", moved.to_string_lossy());

    let updated = projects.set_path(&project.id, &raw).unwrap().unwrap();

    assert_eq!(
        (updated.id.as_str(), updated.name.as_str()),
        (project.id.as_str(), ALPHA)
    );
    assert!(!updated.path.contains('\\') && !updated.path.ends_with('/'));
    assert_eq!(
        Projects::load(&state).get(ALPHA).unwrap().path,
        updated.path
    );
    assert!(projects.set_path("missing", &raw).unwrap().is_none());
}

#[test]
fn set_path_refuses_relative_missing_blank_and_taken_paths() {
    let workspace = TempWorkspace::new("projects_set_path_refused");
    let projects = Projects::load(&workspace.child(STATE_DIR));
    let alpha = projects.add(&repo(&workspace, ALPHA).to_string_lossy());
    let beta = projects.add(&repo(&workspace, BETA).to_string_lossy());
    let missing = workspace.child("nowhere");
    for bad in ["relative/dir", " ", &missing.to_string_lossy(), &beta.path] {
        assert!(projects.set_path(&alpha.id, bad).is_err(), "{bad}");
    }
    assert_eq!(projects.get(ALPHA).unwrap().path, alpha.path);
}

const CORRUPT_DOCUMENT: &str = "[{ \"id\": \"broken";
const PROJECTS_FILE_NAME: &str = "projects.json";

#[test]
fn a_corrupt_projects_file_is_never_overwritten_and_is_reported() {
    let workspace = TempWorkspace::new("projects_corrupt");
    let dir = workspace.path();
    let file = dir.join(PROJECTS_FILE_NAME);
    std::fs::write(&file, CORRUPT_DOCUMENT).unwrap();
    let projects = Projects::load(dir);
    let checkout = repo(&workspace, ALPHA);
    projects.add(&checkout.to_string_lossy());
    assert!(!projects.remove("anything"));
    assert_eq!(std::fs::read(&file).unwrap(), CORRUPT_DOCUMENT.as_bytes());
    let files: Vec<String> = crate::projects::document_error(dir)
        .into_iter()
        .map(|document| document.file)
        .collect();
    assert_eq!(files, vec![PROJECTS_FILE_NAME.to_string()]);
}

#[test]
fn a_registry_that_cannot_be_saved_refuses_every_change() {
    let workspace = TempWorkspace::new("projects_unsaved");
    let dir = workspace.path();
    std::fs::write(dir.join(PROJECTS_FILE_NAME), CORRUPT_DOCUMENT).unwrap();
    let projects = Projects::load(dir);
    let checkout = repo(&workspace, ALPHA);
    let path = checkout.to_string_lossy();

    assert!(projects.try_add(&path).is_err());
    assert!(projects
        .try_discover(&[workspace.child(CODE_DIR)], None)
        .is_err());
    assert!(projects.list().is_empty());
}

#[test]
fn a_trailing_slash_does_not_register_a_checkout_twice() {
    let workspace = TempWorkspace::new("projects_trailing_slash");
    let projects = Projects::load(&workspace.child(STATE_DIR));
    let path = repo(&workspace, ALPHA).to_string_lossy().replace('\\', "/");

    let first = projects.add(&path);
    let again = projects.add(&format!("{path}/"));
    let mut copy = first.clone();
    copy.id = BETA.to_string();
    copy.path = format!("{path}/");

    assert_eq!(again.id, first.id);
    assert_eq!(projects.import(vec![copy]), 0);
    assert_eq!(projects.list().len(), 1);
}

#[test]
fn a_repo_name_finds_its_project_whatever_the_case() {
    let workspace = TempWorkspace::new("projects_by_repo");
    let projects = Projects::load(&workspace.child(STATE_DIR));
    let added = projects.add(&repo(&workspace, ALPHA).to_string_lossy());
    let found = projects
        .by_repo(&ALPHA.to_uppercase())
        .map(|project| project.id);
    assert_eq!(found, Some(added.id));
    assert!(projects.by_repo(BETA).is_none());
}
