use super::session_launch::launch_project;
use super::*;
use crate::models::constants::session_project as project_const;
use aidp_gateway_base::models::start_request::StartRequest;
use aidp_testkit::temp_workspace::TempWorkspace;

const REGISTERED: &str = "registered";
const OUTSIDE: &str = "outside";
const NESTED: &str = "src/deep";
const UNKNOWN_ID: &str = "nope";

fn request(project_id: &str, path: Option<String>) -> StartRequest {
    StartRequest {
        project_id: project_id.to_string(),
        workspace: path.map(|path| WorkspaceRequest {
            kind: WorkspaceKind::Path,
            ticket: None,
            name: None,
            path: Some(path),
        }),
        ..StartRequest::default()
    }
}

#[test]
fn empty_project_id_without_path_is_refused() {
    let workspace = TempWorkspace::new("session_project_none");
    let projects = Projects::load(&workspace.child("state"));
    let error = launch_project(&projects, &request("", None)).unwrap_err();
    assert_eq!(
        error.to_string(),
        project_const::PROJECT_OR_WORKSPACE_REQUIRED
    );
}

#[test]
fn unknown_project_id_stays_not_found() {
    let workspace = TempWorkspace::new("session_project_unknown");
    let projects = Projects::load(&workspace.child("state"));
    let error = launch_project(&projects, &request(UNKNOWN_ID, None)).unwrap_err();
    assert_eq!(
        error.to_string(),
        aidp_gateway_base::models::constants::http_api::PROJECT_NOT_FOUND
    );
}

#[test]
fn path_inside_a_registered_project_resolves_to_it() {
    let workspace = TempWorkspace::new("session_project_inside");
    let root = workspace.child(REGISTERED);
    std::fs::create_dir_all(std::path::Path::new(&root).join(".git")).unwrap();
    let projects = Projects::load(&workspace.child("state"));
    let added = projects.add(&root.to_string_lossy());
    let resolved = |root: String| {
        let nested = format!("{root}/{NESTED}");
        launch_project(&projects, &request("", Some(nested)))
            .unwrap()
            .id
    };
    let root = root.to_string_lossy().into_owned();
    assert_eq!(resolved(root.clone()), added.id);
    let other_case = if cfg!(windows) { added.id.as_str() } else { "" };
    assert_eq!(resolved(root.to_uppercase()), other_case);
}

#[test]
fn unregistered_path_gets_an_ad_hoc_project() {
    let workspace = TempWorkspace::new("session_project_adhoc");
    let projects = Projects::load(&workspace.child("state"));
    let path = workspace.child(OUTSIDE).to_string_lossy().into_owned();
    let project = launch_project(&projects, &request("", Some(path.clone()))).unwrap();
    assert_eq!(
        (project.id.as_str(), project.name.as_str(), project.path),
        ("", OUTSIDE, path)
    );
}
