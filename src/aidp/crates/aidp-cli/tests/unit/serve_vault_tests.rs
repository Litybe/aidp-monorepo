use super::*;

/// `--no-vault` wins over `--vault`; with neither the environment is left alone.
#[test]
fn serve_exports_the_vault_the_flags_name() {
    let vault = PathBuf::from("scratch-vault");
    assert_eq!(
        serve_vault(false, Some(vault.clone())),
        Some("scratch-vault".into())
    );
    assert_eq!(serve_vault(true, Some(vault)), Some("off".into()));
    assert_eq!(serve_vault(false, None), None);
}
