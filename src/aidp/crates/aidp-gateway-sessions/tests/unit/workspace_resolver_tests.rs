use super::*;
use aidp_gateway_base::models::constants::hermes_home::SCRATCH_DIR;
use aidp_testkit::fake_git::FakeGit;
use aidp_util::env::HERMES_HOME_ENV;

const REPO: &str = "repo";

fn project(path: &Path) -> ProjectRef {
    ProjectRef {
        id: "p".to_string(),
        path: path.to_path_buf(),
        repo: REPO.to_string(),
    }
}

fn request(kind: WorkspaceKind) -> WorkspaceRequest {
    WorkspaceRequest {
        kind,
        ticket: None,
        name: None,
        path: None,
    }
}

#[test]
fn scratch_names_follow_the_pattern() {
    for valid in ["a", "0x", "my-scratch-1", &"a".repeat(41)] {
        assert!(is_valid_scratch_name(valid), "{valid}");
    }
    for invalid in ["", "-a", "A", "a_b", "a/b", "a b", "..", &"a".repeat(42)] {
        assert!(!is_valid_scratch_name(invalid), "{invalid}");
    }
}

#[test]
fn project_kind_resolves_to_the_project_path() {
    let dir = tempfile::tempdir().unwrap();
    let workspace = resolve_workspace(
        &FakeGit::new(),
        &request(WorkspaceKind::Project),
        &project(dir.path()),
        None,
    )
    .unwrap();
    assert_eq!(workspace.kind, WorkspaceKind::Project);
    assert_eq!(workspace.path, dir.path());
}

#[test]
fn existing_path_is_canonicalized() {
    let root = tempfile::tempdir().unwrap();
    let inner = root.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    let resolved = check_path(inner.to_str().unwrap()).unwrap();
    assert_eq!(
        resolved,
        aidp_util::paths::plain_path(&std::fs::canonicalize(&inner).unwrap())
    );
}

#[test]
fn parent_traversal_is_forbidden() {
    let root = tempfile::tempdir().unwrap();
    let inner = root.path().join("inner");
    std::fs::create_dir_all(&inner).unwrap();
    let sneaky = format!("{}/../", inner.display());
    let error = check_path(&sneaky).unwrap_err();
    assert_eq!(error.status, ApiStatus::Forbidden);
}

#[test]
fn relative_or_missing_path_is_a_bad_request() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(
        check_path("relative/dir").unwrap_err().status,
        ApiStatus::BadRequest
    );
    let missing = root.path().join("missing");
    assert_eq!(
        check_path(missing.to_str().unwrap()).unwrap_err().status,
        ApiStatus::BadRequest
    );
}

#[test]
fn image_base_roots_are_projects_vault_worktrees_root_and_hermes_scratch() {
    let worktrees = tempfile::tempdir().unwrap();
    let hermes = tempfile::tempdir().unwrap();
    let scratch = hermes.path().join(SCRATCH_DIR);
    std::fs::create_dir_all(&scratch).unwrap();
    let _env = aidp_testkit::env_guard::EnvGuard::with(&[
        (aidp_util::env::WORKTREE_ROOT_ENV, worktrees.path().to_str()),
        (HERMES_HOME_ENV, hermes.path().to_str()),
    ]);
    let defaults = image_base_roots(&[PathBuf::from("p")], Some(Path::new("v")));
    assert_eq!(
        defaults,
        vec![
            PathBuf::from("p"),
            PathBuf::from("v"),
            worktrees.path().to_path_buf(),
            scratch
        ]
    );
}

#[test]
fn missing_ticket_worktree_is_a_conflict() {
    let vault = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut ticket = request(WorkspaceKind::Ticket);
    ticket.ticket = Some("LOC-9".to_string());
    let error = resolve_workspace(
        &FakeGit::new(),
        &ticket,
        &project(dir.path()),
        Some(vault.path()),
    )
    .unwrap_err();
    assert_eq!(error.status, ApiStatus::Conflict);
    assert_eq!(error.status.status(), 409);
}

#[test]
fn scratch_without_vault_is_a_config_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut scratch = request(WorkspaceKind::Scratch);
    scratch.name = Some("ok-name".to_string());
    let error =
        resolve_workspace(&FakeGit::new(), &scratch, &project(dir.path()), None).unwrap_err();
    assert_eq!(error.status, ApiStatus::Config);
}

#[test]
fn scratch_with_invalid_name_is_a_bad_request() {
    let dir = tempfile::tempdir().unwrap();
    let vault = tempfile::tempdir().unwrap();
    let mut scratch = request(WorkspaceKind::Scratch);
    scratch.name = Some("Bad Name".to_string());
    let error = resolve_workspace(
        &FakeGit::new(),
        &scratch,
        &project(dir.path()),
        Some(vault.path()),
    )
    .unwrap_err();
    assert_eq!(error.status, ApiStatus::BadRequest);
}

#[test]
fn verbatim_and_plain_windows_spellings_are_compared_as_one_path() {
    let verbatim_root = r"\\?\C:\Users\x\Temp\.tmpA";
    let verbatim_inner = r"\\?\C:\Users\x\Temp\.tmpA\inner";
    assert!(is_inside_root(verbatim_inner, verbatim_root));
    assert!(is_inside_root(
        r"C:\Users\x\Temp\.tmpA\inner",
        verbatim_root
    ));
    assert!(is_inside_root(verbatim_inner, r"c:\users\x\temp\.tmpa"));
    assert!(is_inside_root(r"\\?\UNC\srv\share\a", r"\\srv\share"));
    assert!(!is_inside_root(
        r"\\?\C:\Users\x\Temp\.tmpAB",
        verbatim_root
    ));
    assert!(!is_inside_root(r"\\?\D:\Users\x\Temp\.tmpA", verbatim_root));
}
