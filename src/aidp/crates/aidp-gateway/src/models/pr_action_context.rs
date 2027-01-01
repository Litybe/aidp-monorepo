use aidp_gateway_base::bus::Bus;
use aidp_gateway_flows::prs::PrStatusCache;

/// What the daemon shares with every action: the status cache, the bus and the vault.
pub struct PrActionContext<'a> {
    pub cache: &'a PrStatusCache,
    pub bus: &'a Bus,
    pub vault_root: Option<&'a std::path::Path>,
}
