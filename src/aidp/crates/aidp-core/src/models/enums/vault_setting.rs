use crate::models::vault::Vault;

/// What `AIDP_VAULT`, then `~/.aidp/config.json`, say about the vault.
pub(crate) enum VaultSetting {
    Disabled,
    Found(Vault),
    Unset,
}
