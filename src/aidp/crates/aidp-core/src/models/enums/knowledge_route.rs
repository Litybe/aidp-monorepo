use serde::{Deserialize, Serialize};

aidp_util::string_enum! {
    /// The kind of work a knowledge block is meant for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    pub enum KnowledgeRoute {
        Code = "code",
        Art = "art",
        Map = "map",
        Doc = "doc",
        Audio = "audio",
        Tooling = "tooling",
    }
}
