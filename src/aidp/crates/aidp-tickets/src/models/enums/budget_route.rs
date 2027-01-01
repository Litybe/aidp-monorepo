use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The work route of a ticket, as the token budget and the model policy see it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    pub enum BudgetRoute {
        Code = "code",
        Art = "art",
        Map = "map",
        Doc = "doc",
        Audio = "audio",
    }
}

impl BudgetRoute {
    /// Parses a route name, ignoring case and surrounding blanks.
    pub fn parse(value: &str) -> Option<BudgetRoute> {
        Self::from_label(&value.trim().to_ascii_lowercase())
    }
}
