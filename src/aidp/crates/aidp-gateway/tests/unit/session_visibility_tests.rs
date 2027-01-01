use super::*;

#[test]
fn hidden_roots_match_by_component() {
    let vault = Path::new(r"D:\AIDP\Vault");
    let appdata = Path::new(r"C:\Users\u\AppData\Roaming");
    let roots = [vault, appdata];
    assert!(is_under_any(r"D:\AIDP\Vault\x", &roots));
    assert!(is_under_any("D:/AIDP/Vault/x", &roots));
    assert!(is_under_any(r"D:\AIDP\\Vault\x", &roots));
    assert!(is_under_any("D:/AIDP//Vault", &roots));
    assert!(!is_under_any(r"D:\AIDP\Vault2", &roots));
    assert!(!is_under_any(r"D:\AIDP\.claude\worktrees\foo", &roots));
    assert!(is_under_any(r"C:\Users\u\AppData\Roaming\Claude\x", &roots));
    assert!(is_under_any("C:/Users/u/AppData/Roaming/Claude/x", &roots));
    assert!(!hidden_session_cwd("", Some(vault)));
}
