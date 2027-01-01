use super::*;

#[test]
fn knowledge_roots_sit_under_the_knowledge_folder_of_the_vault() {
    let vault = Path::new("vault");
    let root = knowledge_root(vault, "game");
    assert_eq!(root.source, Source::Knowledge);
    assert_eq!(root.dir, vault.join("Knowledge").join("game"));
    assert_eq!(root.prefix, "Knowledge/game");
    let global = global_knowledge_root(vault);
    assert_eq!(global.dir, vault.join("Knowledge").join("_global"));
    assert_eq!(global.prefix, "Knowledge/_global");
}

#[test]
fn an_unsafe_issue_has_no_ticket_mirror() {
    assert_eq!(
        ticket_mirror(Path::new("vault"), Path::new("repo"), "../secret"),
        None
    );
}
