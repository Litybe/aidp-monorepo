use super::WorkspaceKind;
use std::str::FromStr;

#[test]
fn from_str_reads_every_spelling_serde_reads() {
    for kind in WorkspaceKind::ALL {
        assert_eq!(WorkspaceKind::from_str(kind.as_str()).unwrap(), kind);
    }
    assert_eq!(
        WorkspaceKind::from_str("worktree").unwrap(),
        WorkspaceKind::Ticket
    );
    assert_eq!(
        WorkspaceKind::from_str("Ticket").unwrap_err().to_string(),
        "unknown workspace kind \"Ticket\""
    );
}
