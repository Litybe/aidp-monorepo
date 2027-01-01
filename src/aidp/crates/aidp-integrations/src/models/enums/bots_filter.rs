use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// How bot-authored pull requests are treated by a listing.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
    pub enum BotsFilter {
        #[default]
        Hide = "hide",
        Show = "show",
        Only = "only",
    }
}
