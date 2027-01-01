use serde::Serialize;

aidp_util::string_enum! {
    /// Why `git-checkout` or `git-restore` left the main checkout where it was.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
    pub enum CheckoutReason {
        Dirty = "dirty-checkout",
        Stale = "stale-branch",
        AlreadyOnBase = "already-on-base",
    }
}
